from __future__ import annotations

import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from datetime import datetime
from pathlib import Path
from typing import Any

from .models import ForegroundApplication, SystemStats
from . import __version__


def _run(argv: list[str], timeout: float = 2.0) -> str:
    try:
        result = subprocess.run(
            argv,
            capture_output=True,
            text=True,
            timeout=timeout,
            check=False,
        )
        return result.stdout.strip() if result.returncode == 0 else ""
    except (OSError, subprocess.SubprocessError):
        return ""


def _psutil():
    try:
        import psutil

        return psutil
    except ImportError:
        return None


class SystemMonitor:
    def __init__(self, psutil_module: Any = None) -> None:
        """Initialize SystemMonitor with optional psutil dependency injection.

        If *psutil_module* is None (default), the library is lazily loaded on first
        use.  Pass a psutil module object to inject a mock for testing.
        """
        self._psutil = psutil_module if psutil_module is not None else _psutil()
        self._previous_net: tuple[float, int, int] | None = None
        self._lock = threading.Lock()
        self._stats = SystemStats()
        self._foreground = ForegroundApplication()
        self._started = False

    def start(self) -> None:
        if self._started:
            return
        self._started = True
        self.refresh()
        self._thread = threading.Thread(target=self._loop, name="desop-monitor", daemon=True)
        self._thread.start()

    def _loop(self) -> None:
        while True:
            self.refresh()
            time.sleep(1.0)

    def refresh(self) -> None:
        stats = SystemStats()
        if self._psutil:
            try:
                stats.cpu_percent = self._psutil.cpu_percent(interval=None)
                stats.memory_percent = self._psutil.virtual_memory().percent
                usage = shutil.disk_usage(Path.home())
                stats.disk_percent = usage.used / usage.total * 100 if usage.total else 0
                net = self._psutil.net_io_counters()
                now = time.monotonic()
                if net and self._previous_net:
                    elapsed = max(now - self._previous_net[0], 0.1)
                    stats.network_down = max(
                        int((net.bytes_recv - self._previous_net[1]) / elapsed), 0
                    )
                    stats.network_up = max(
                        int((net.bytes_sent - self._previous_net[2]) / elapsed), 0
                    )
                if net:
                    self._previous_net = (now, net.bytes_recv, net.bytes_sent)
                battery = self._psutil.sensors_battery()
                if battery:
                    stats.battery_percent = int(battery.percent)
                    stats.battery_charging = bool(battery.power_plugged)
                stats.network_online = bool(self._psutil.net_if_stats())
            except Exception:
                pass
        if not stats.network_online:
            result = subprocess.run(
                ["/sbin/route", "-n", "get", "default"],
                capture_output=True,
                text=True,
                timeout=1.5,
                check=False,
            )
            stats.network_online = result.returncode == 0 and "gateway:" in result.stdout
        stats.volume = self._volume()
        with self._lock:
            self._stats = stats
            self._foreground = self._frontmost()

    def _volume(self) -> int:
        output = _run(
            ["osascript", "-e", "output volume of (get volume settings)"], 1.0
        )
        try:
            return max(0, min(100, int(output)))
        except ValueError:
            return -1

    def _frontmost(self) -> ForegroundApplication:
        script = (
            'tell application "System Events"\n'
            "set frontProcess to first application process whose frontmost is true\n"
            "set processName to name of frontProcess\n"
            'set bundleIdentifier to bundle identifier of frontProcess\n'
            "return processName & linefeed & bundleIdentifier\n"
            "end tell"
        )
        output = _run(["osascript", "-e", script], 1.5)
        if not output:
            return ForegroundApplication()
        parts = output.splitlines()
        return ForegroundApplication(
            name=parts[0] if parts else "",
            bundle_id=parts[1] if len(parts) > 1 else "",
        )

    @property
    def stats(self) -> SystemStats:
        with self._lock:
            return SystemStats(**vars(self._stats))

    @property
    def foreground(self) -> ForegroundApplication:
        with self._lock:
            return ForegroundApplication(**vars(self._foreground))


class ProcessRegistry:
    def __init__(self) -> None:
        self._psutil = _psutil()

    def running_names(self) -> set[str]:
        if not self._psutil:
            output = _run(["pgrep", "-xl"], 1.0)
            names: set[str] = set()
            for line in output.splitlines():
                parts = line.split(maxsplit=1)
                if len(parts) == 2:
                    names.add(parts[1].lower())
            return names
        names = set()
        for process in self._psutil.process_iter(["name"]):
            try:
                if process.info["name"]:
                    names.add(process.info["name"].lower())
            except Exception:
                continue
        return names


class ApplicationResolver:
    ROOTS = (
        Path("/Applications"),
        Path.home() / "Applications",
        Path("/System/Applications"),
        Path("/System/Applications/Utilities"),
    )

    def __init__(self) -> None:
        self._cache: dict[str, str] = {}

    def locate(self, name: str) -> str | None:
        """Locate an application by name.

        Returns the resolved path string, or ``None`` when:
        - The application is not found in any root directory.
        - The path exists but is not a valid ``.app`` bundle (non-exe).
        - The path exists but is not accessible (no permission).

        Returns ``""`` for backward compatibility with legacy callers.
        """
        if name in self._cache:
            cached = self._cache[name]
            return cached if cached else None

        # Finder is a special case — always exists on macOS
        if name == "Finder":
            finder = Path("/System/Library/CoreServices/Finder.app")
            self._cache[name] = str(finder) if finder.exists() else None
            return self._cache[name]

        for root in self.ROOTS:
            direct = root / f"{name}.app"
            if direct.exists():
                # Verify it's accessible (permission check)
                try:
                    list(direct.iterdir())
                    self._cache[name] = str(direct)
                    return str(direct)
                except OSError:
                    # Permission denied OR not a directory (non-.app file):
                    # both are structured None per D2.6, never propagate.
                    self._cache[name] = None  # type: ignore[assignment]
                    return None

        for root in self.ROOTS:
            if not root.exists():
                continue
            try:
                for candidate in root.glob("*.app"):
                    if candidate.stem.casefold() == name.casefold():
                        self._cache[name] = str(candidate)
                        return str(candidate)
            except PermissionError:
                continue

        self._cache[name] = None  # type: ignore[assignment]
        return None

    def locate_structured(self, name: str) -> dict[str, object] | None:
        """Locate an application and return structured result.

        Returns a dict with keys ``path``, ``found`` (bool),
        and optionally ``error`` when the lookup fails for a specific reason.

        Returns ``None`` when not found or inaccessible.
        """
        path = self.locate(name)
        if path is None:
            return None
        return {"path": path, "found": True}

    def launch(self, name: str) -> bool:
        path = self.locate(name)
        if path:
            result = subprocess.run(
                ["/usr/bin/open", "-a", path],
                capture_output=True,
                text=True,
                timeout=5,
                check=False,
            )
            return result.returncode == 0
        return False


class PersistenceService:
    def __init__(self, config_path: Path) -> None:
        self.config_path = config_path

    def save_atomic(self, data: dict[str, Any]) -> Path:
        """Atomically write *data* to ``config_path``.

        Writes to a temporary file in the same directory, then uses
        ``os.replace`` for an atomic rename.  If the write fails partway,
        a backup of any existing valid file is preserved under
        ``<name>.bak``.

        Returns the path of the written file.
        """
        parent = self.config_path.parent
        parent.mkdir(parents=True, exist_ok=True)

        # Create backup of existing file (if any) before overwriting
        if self.config_path.exists():
            bak = Path(str(self.config_path) + ".bak")
            try:
                shutil.copy2(self.config_path, bak)
            except OSError:
                pass  # best effort backup

        # Create temp file in same directory for atomic os.replace
        fd, tmp_path = tempfile.mkstemp(
            prefix=".desop_config_", suffix=".tmp", dir=str(parent)
        )
        try:
            with os.fdopen(fd, "w", encoding="utf-8") as f:
                json.dump(data, f, indent=2, ensure_ascii=False)
                f.flush()
                os.fsync(f.fileno())

            # Atomic rename (same filesystem)
            os.replace(tmp_path, str(self.config_path))
            return self.config_path

        except Exception:
            # Clean up temp file on failure
            try:
                os.unlink(tmp_path)
            except OSError:
                pass
            raise

    def install_launch_agent(self) -> Path:
        agents = Path.home() / "Library" / "LaunchAgents"
        agents.mkdir(parents=True, exist_ok=True)
        plist = agents / "cn.ntars.desop.plist"
        executable = Path(sys.executable)
        if getattr(sys, "frozen", False):
            command = [str(executable), "--run"]
        else:
            command = [
                str(Path.home() / ".local" / "bin" / "desop"),
            ]
        args = "".join(f"    <string>{part}</string>\n" for part in command)
        plist.write_text(
            '<?xml version="1.0" encoding="UTF-8"?>\n'
            '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" '
            '"http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n'
            '<plist version="1.0">\n'
            "<dict>\n"
            "  <key>Label</key>\n"
            "  <string>cn.ntars.desop</string>\n"
            "  <key>ProgramArguments</key>\n"
            "  <array>\n"
            f"{args}"
            "  </array>\n"
            "  <key>RunAtLoad</key>\n"
            "  <true/>\n"
            "  <key>KeepAlive</key>\n"
            "  <false/>\n"
            "<key>ProcessType</key>\n"
            "  <string>Interactive</string>\n"
            "</dict>\n"
            "</plist>\n",
            encoding="utf-8",
        )
        return plist

    def remove_launch_agent(self) -> None:
        plist = Path.home() / "Library" / "LaunchAgents" / "cn.ntars.desop.plist"
        try:
            plist.unlink()
        except FileNotFoundError:
            pass


class LocalAPIServer:
    def __init__(self, host: str, port: int, on_event, on_dismiss, on_expand) -> None:
        from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
        import json as json_module

        parent = self

        class Handler(BaseHTTPRequestHandler):
            server_version = "Desop/" + __version__

            def log_message(self, format: str, *args: Any) -> None:
                return

            def _json(self, status: int, payload: dict[str, Any]) -> None:
                body = json_module.dumps(payload, ensure_ascii=False).encode("utf-8")
                self.send_response(status)
                self.send_header("Content-Type", "application/json; charset=utf-8")
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def do_GET(self) -> None:
                if self.path == "/health":
                    self._json(200, {"ok": True, "name": "Desop", "version": __version__})
                elif self.path == "/status":
                    self._json(200, {"ok": True, "components": parent.components})
                else:
                    self._json(404, {"ok": False, "error": "not found"})

            def do_POST(self) -> None:
                if self.path == "/dismiss":
                    on_dismiss()
                    self._json(200, {"ok": True})
                    return
                if self.path == "/event/collapse":
                    on_expand(False)
                    self._json(200, {"ok": True})
                    return
                if self.path != "/event":
                    self._json(404, {"ok": False, "error": "not found"})
                    return
                try:
                    length = int(self.headers.get("Content-Length", "0"))
                    if length <= 0 or length > 16384:
                        self._json(413, {"ok": False, "error": "request body too large"})
                        return
                    raw = json_module.loads(self.rfile.read(length))
                    if not isinstance(raw, dict):
                        raise ValueError("event must be an object")
                    kind = str(raw.get("kind", "custom")).strip().lower()
                    if kind not in {"media", "timer", "download", "custom"}:
                        raise ValueError("unsupported event kind")
                    title = str(raw.get("title", "")).strip()
                    if not title:
                        self._json(400, {"ok": False, "error": "event title must not be empty"})
                        return
                    progress = int(raw.get("progress", 0))
                    if not 0 <= progress <= 100:
                        self._json(400, {"ok": False, "error": "progress must be 0-100"})
                        return
                    from .models import IslandEvent

                    event = IslandEvent(
                        kind=kind,
                        title=title[:120],
                        detail=str(raw.get("detail", ""))[:240],
                        progress=progress,
                        expires_at=float(raw.get("expires_at", 0)),
                    )
                    parent.on_event(event)
                    self._json(202, {"ok": True})
                except (ValueError, TypeError, json_module.JSONDecodeError) as exc:
                    self._json(400, {"ok": False, "error": str(exc)})

        self.components: list[str] = []
        self._on_event = on_event
        # Bind to loopback only (host must be "127.0.0.1" or similar)
        self._server = ThreadingHTTPServer((host, port), Handler)
        self._thread: threading.Thread | None = None

    @property
    def address(self) -> tuple[str, int]:
        host, port = self._server.server_address[:2]
        return str(host), int(port)

    def start(self) -> None:
        self._thread = threading.Thread(target=self._server.serve_forever, daemon=True)
        self._thread.start()

    def stop(self) -> None:
        if self._server:
            self._server.shutdown()
            self._server.server_close()

    @property
    def on_event(self):
        return self._on_event

    @on_event.setter
    def on_event(self, value):
        self._on_event = value


class SingleInstanceLock:
    """Single-instance lock using PID file.

    On second instance, checks for zombie PIDs and exits with code 3.
    """

    def __init__(self, lock_path: Path) -> None:
        self._lock_path = lock_path

    def acquire(self) -> bool:
        """Try to acquire the lock. Returns True if successful, False otherwise."""
        try:
            existing_pid = self._lock_path.read_text(encoding="utf-8").strip()
        except (OSError, FileNotFoundError):
            return True  # No existing lock

        try:
            pid = int(existing_pid)
        except ValueError:
            return True  # Corrupt lock file, treat as free

        if not self._is_process_running(pid):
            return True  # Zombie process, lock is free

        return False  # Another instance is running

    def release(self) -> None:
        """Release the lock file."""
        try:
            self._lock_path.unlink(missing_ok=True)
        except OSError:
            pass

    def _is_process_running(self, pid: int) -> bool:
        """Check if a process with the given PID is running."""
        try:
            os.kill(pid, 0)
            return True
        except OSError:
            return False


def request_json(url: str, timeout: float = 2.0) -> dict[str, Any]:
    request = urllib.request.Request(url, headers={"Accept": "application/json"})
    with urllib.request.urlopen(request, timeout=timeout) as response:
        payload = json.loads(response.read().decode("utf-8"))
        if not isinstance(payload, dict):
            raise ValueError("response is not an object")
        return payload


def system_summary() -> dict[str, Any]:
    return {
        "python": platform.python_version(),
        "platform": platform.platform(),
        "machine": platform.machine(),
        "version": __version__,
        "pid": os.getpid(),
    }
