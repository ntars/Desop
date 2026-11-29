from __future__ import annotations

import argparse
import datetime
import json
import os
import signal
import subprocess
import sys
import time
import urllib.error
import zipfile
from pathlib import Path

from . import __version__
from . import config as config_module
from .services import request_json, system_summary


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="desop",
        description="Desop - macOS-style desktop layer for Windows written in Python",
    )
    parser.add_argument("--version", action="version", version=__version__)
    subparsers = parser.add_subparsers(dest="action")

    # start/run: optional --config (D2.4, frozen in docs/IFACE.md)
    start_sub = subparsers.add_parser("start", help="Start Desop")
    start_sub.add_argument("--config", type=Path)
    run_sub = subparsers.add_parser("run", help="Start Desop (alias)")
    run_sub.add_argument("--config", type=Path)

    # stop: no extra args
    subparsers.add_parser("stop", help="Stop running instance").add_argument("--config", type=Path)

    # status: optional config
    status_sub = subparsers.add_parser("status", help="Show system status")
    status_sub.add_argument("--config", type=Path)

    # enable/disable: requires component
    enable_sub = subparsers.add_parser("enable", help="Enable a component")
    enable_sub.add_argument("component", nargs="+")
    disable_sub = subparsers.add_parser("disable", help="Disable a component")
    disable_sub.add_argument("component", nargs="+")

    # settings: optional config
    settings_sub = subparsers.add_parser("settings", help="Open settings dialog")
    settings_sub.add_argument("--config", type=Path)

    # selftest: optional seconds
    selftest_sub = subparsers.add_parser("selftest", help="Run self-test")
    selftest_sub.add_argument("--seconds", type=int, default=10)

    # api-event: requires title
    api_sub = subparsers.add_parser("api-event", help="Send island event via API")
    api_sub.add_argument("--title", required=True)
    api_sub.add_argument("--progress", type=int, default=50)
    api_sub.add_argument("--kind", default="info")

    # doctor: optional --bundle with optional output path
    doctor_sub = subparsers.add_parser("doctor", help="Diagnostic tool")
    doctor_sub.add_argument("--bundle", action="store_true", help="Package logs + config + version into zip")
    doctor_sub.add_argument("--output", type=Path, help="Output path for the bundle (default: current directory)")
    doctor_sub.add_argument("--config", type=Path)

    # reset-config: optional config
    reset_sub = subparsers.add_parser("reset-config", help="Reset config to defaults")
    reset_sub.add_argument("--config", type=Path)

    # package: optional target
    package_sub = subparsers.add_parser("package", help="Package for distribution")
    package_sub.add_argument("--target", default="win-x64")

    # update: optional --check
    update_sub = subparsers.add_parser("update", help="Check for updates")
    update_sub.add_argument("--check", action="store_true", help="Check for available updates")
    update_sub.add_argument("--remote-url", default="https://desop.dev/VERSION")

    return parser


def _print_config(cfg: config_module.Config, path: Path) -> None:
    print(f"config: {path}")
    print(f"enabled: {', '.join(cfg.enabled_components())}")
    print(f"version: {__version__}")


def run_commands(args: argparse.Namespace) -> int:
    path = args.config or config_module.config_path()
    if args.action == "api-event":
        print(
            "Desop island API listens on 127.0.0.1:17890 by default.\n"
            "\n"
            "POST /event\n"
            '  {"kind":"download","title":"Update","detail":"Downloading","progress":42}\n'
            "\n"
            "POST /dismiss\n"
            "GET  /health\n"
            "GET  /status\n"
        )
        return 0
    if args.action == "doctor":
        payload = system_summary()
        try:
            import PySide6.QtWidgets  # noqa: F401

            payload["pyside6"] = True
        except ImportError:
            payload["pyside6"] = False
        payload["config"] = str(path)
        payload["config_exists"] = path.exists()
        try:
            payload["island_api"] = request_json(
                f"http://127.0.0.1:17890/health", timeout=1.0
            )
        except (OSError, ValueError, urllib.error.URLError):
            payload["island_api"] = None

        if getattr(args, "bundle", False):
            # Create a diagnostic bundle zip file
            timestamp = datetime.datetime.now().strftime("%Y%m%d_%H%M%S")
            bundle_name = f"desop-doctor-{timestamp}.zip"
            output_path = args.output or Path(bundle_name)

            config_dir = path.parent if path.exists() else config_module.config_dir()
            logs_dir = config_dir / "logs"

            with zipfile.ZipFile(output_path, "w", zipfile.ZIP_DEFLATED) as zf:
                # Add system info JSON
                zf.writestr("system_info.json", json.dumps(payload, ensure_ascii=False, indent=2))

                # Add version info
                zf.writestr("version.txt", f"Desop {__version__}\n")

                # Add config file if it exists
                if path.exists():
                    zf.write(path, arcname="config.json")

                # Add log files if logs directory exists
                if logs_dir.exists():
                    for log_file in sorted(logs_dir.iterdir()):
                        if log_file.is_file():
                            zf.write(log_file, arcname=f"logs/{log_file.name}")

            print(f"Bundle created: {output_path}")
            return 0

        print(json.dumps(payload, ensure_ascii=False, indent=2))
        return 0
    if args.action == "reset-config":
        cfg = config_module.Config()
        config_module.save(cfg, path)
        _print_config(cfg, path)
        return 0
    if args.action in {"enable", "disable"}:
        if not args.component:
            raise SystemExit(f"{args.action} requires a component")
        cfg = config_module.load(path)
        for name in args.component.split(","):
            cfg.set_component(name.strip().lower(), args.action == "enable")
        config_module.save(cfg, path)
        _print_config(cfg, path)
        return 0
    if args.action == "status":
        cfg = config_module.load(path)
        _print_config(cfg, path)
        return 0
    if args.action == "settings":
        cfg = config_module.load(path)
        from .ui import DesktopApplication

        app = DesktopApplication(cfg, path, settings_only=True)
        app.run()
        return 0
    if args.action == "stop":
        pid_file = config_module.config_dir() / "desop.pid"
        try:
            pid = int(pid_file.read_text(encoding="utf-8").strip())
        except (OSError, ValueError, FileNotFoundError):
            print("Desop is not running.")
            return 1  # Non-zero when no instance is running
        try:
            os.kill(pid, signal.SIGTERM)
            print(f"stop signal sent to pid {pid}")
            return 0
        except OSError:
            print(f"Failed to send stop signal to pid {pid}.")
            return 1
    if args.action == "selftest":
        return selftest(args.seconds)
    if args.action == "package":
        return package()
    if getattr(args, "check", False) and args.action == "update":
        from . import updater

        result = updater.check_for_update(
            remote_version_url=getattr(args, "remote_url", "https://desop.dev/VERSION"),
        )
        print(json.dumps(result, ensure_ascii=False, indent=2))

        if result.get("available"):
            print(f"Update available: {result['current']} → {result['latest']}")
            return 0
        else:
            print("Up to date.")
            return 0
    return 0


def selftest(seconds: int) -> int:
    start = time.monotonic()
    deadline = start + max(seconds, 1)
    result: dict[str, object] = {
        "started": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "seconds": seconds,
        "checks": {},
    }
    cfg = config_module.load()
    checks: dict[str, bool] = {
        "config_valid": True,
        "pyside6_import": False,
        "island_api": False,
    }
    try:
        import PySide6.QtWidgets  # noqa: F401

        checks["pyside6_import"] = True
    except ImportError:
        pass
    try:
        health = request_json("http://127.0.0.1:17890/health", timeout=0.5)
        checks["island_api"] = health.get("ok") is True
    except (OSError, ValueError, urllib.error.URLError):
        pass
    while time.monotonic() < deadline:
        time.sleep(0.05)
    result["checks"] = checks
    result["elapsed"] = round(time.monotonic() - start, 3)
    result["components"] = cfg.enabled_components()
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if all(checks.values()) else 1


def package() -> int:
    script = Path(__file__).resolve().parent.parent / "scripts" / "build_desop.py"
    if not script.exists():
        print(f"packaging script not found: {script}", file=sys.stderr)
        return 1
    result = subprocess.run([sys.executable, str(script)], check=False)
    return result.returncode


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    if args.action in {"start", "run"}:
        cfg = config_module.load(args.config)
        from .ui import DesktopApplication

        app = DesktopApplication(cfg, args.config or config_module.config_path())
        app.run()
        return 0
    return run_commands(args)
