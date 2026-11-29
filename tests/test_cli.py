"""D2.4: CLI exit code matrix.

验收: .venv/bin/python -m pytest tests/test_cli.py -q
矩阵: status 0; 未知动作 2; stop 无实例非 0; 第二实例 3; doctor 0。
"""

from __future__ import annotations

import os
from pathlib import Path

import pytest

from desop.cli import main


def test_status_returns_0(tmp_path: Path):
    cfg = tmp_path / "config.json"
    assert main(["status", "--config", str(cfg)]) == 0


def test_unknown_action_returns_2():
    with pytest.raises(SystemExit) as exc:
        main(["unknown_action_xyz"])
    assert exc.value.code == 2


def test_stop_no_instance_returns_nonzero(tmp_path: Path, monkeypatch):
    import desop.config as config_module

    monkeypatch.setattr(config_module, "config_dir", lambda: tmp_path)
    assert main(["stop"]) != 0


def test_doctor_returns_0(tmp_path: Path):
    assert main(["doctor", "--config", str(tmp_path / "config.json")]) == 0


def test_second_instance_returns_3(tmp_path: Path, monkeypatch):
    """Lock check runs before QApplication construction (ui.py:294-298),
    so a live PID file makes main(['start']) exit 3 without a GUI."""
    import desop.config as config_module

    (tmp_path / "desop.pid").write_text(str(os.getpid()), encoding="utf-8")
    monkeypatch.setattr(config_module, "config_dir", lambda: tmp_path)
    monkeypatch.setattr(
        config_module, "config_path", lambda: tmp_path / "config.json"
    )

    with pytest.raises(SystemExit) as exc:
        main(["start"])
    assert exc.value.code == 3
