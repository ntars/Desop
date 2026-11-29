"""D2.2: PersistenceService atomic write verification.

验收: .venv/bin/python -m pytest tests/test_persistence.py -q
"""

from __future__ import annotations

import json
import threading
from pathlib import Path

from desop.services import PersistenceService


class TestPersistenceServiceAtomic:
    """Manual 4.3 D2.2: temp file -> os.replace; corruption backup; concurrent writes."""

    def test_save_and_read(self, tmp_path: Path):
        config = tmp_path / "config.json"
        svc = PersistenceService(config)
        data = {"schema_version": 1, "dock": {"enabled": True}}
        result = svc.save_atomic(data)

        assert result == config
        loaded = json.loads(config.read_text(encoding="utf-8"))
        assert loaded == data

    def test_uses_temp_then_os_replace(self, tmp_path: Path, monkeypatch):
        """Implementation assertion (mirrors manual 4.3 note on D2.3):
        the write goes through a temp file in the same directory and os.replace.
        """
        import desop.services as services

        calls: list[tuple[str, str]] = []
        real_replace = services.os.replace

        def spy_replace(src, dst):
            calls.append((str(src), str(dst)))
            return real_replace(src, dst)

        monkeypatch.setattr(services.os, "replace", spy_replace)

        config = tmp_path / "config.json"
        svc = PersistenceService(config)
        svc.save_atomic({"key": "value"})

        assert len(calls) == 1
        src, dst = calls[0]
        assert dst == str(config)
        assert Path(src).parent == tmp_path
        assert Path(src).name.startswith(".desop_config_")
        assert Path(src).name.endswith(".tmp")
        assert not Path(src).exists()  # renamed away by os.replace

    def test_overwrite_is_atomic(self, tmp_path: Path):
        config = tmp_path / "config.json"
        svc = PersistenceService(config)
        svc.save_atomic({"key": "value1"})
        svc.save_atomic({"key": "value2"})
        assert json.loads(config.read_text(encoding="utf-8"))["key"] == "value2"

    def test_corruption_creates_backup(self, tmp_path: Path):
        config = tmp_path / "config.json"
        svc = PersistenceService(config)
        svc.save_atomic({"valid": True})

        # Simulate a truncated/corrupted file, then write again.
        config.write_text('{"valid": true, "corrupt"', encoding="utf-8")
        svc.save_atomic({"new": True})

        bak = Path(str(config) + ".bak")
        assert bak.exists()
        assert "corrupt" in bak.read_text(encoding="utf-8")
        # The live file is the new valid data.
        assert json.loads(config.read_text(encoding="utf-8")) == {"new": True}

    def test_concurrent_writes_no_loss(self, tmp_path: Path):
        config = tmp_path / "config.json"
        svc = PersistenceService(config)
        errors: list[Exception] = []

        def write_n(n: int) -> None:
            try:
                svc.save_atomic({"iteration": n})
            except Exception as exc:  # pragma: no cover - failure path
                errors.append(exc)

        threads = [threading.Thread(target=write_n, args=(i,)) for i in range(8)]
        for t in threads:
            t.start()
        for t in threads:
            t.join()

        assert errors == []
        final = json.loads(config.read_text(encoding="utf-8"))
        assert "iteration" in final
        assert not list(tmp_path.glob(".desop_config_*.tmp"))
