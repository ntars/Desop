"""D2.6: ApplicationResolver structured None for error cases.

验收: .venv/bin/python -m pytest tests/test_resolver.py -q
三类: 路径不存在; 无权限; 非 exe —— 返回结构化 None 而非抛异常。
"""

from __future__ import annotations

from pathlib import Path

from desop.services import ApplicationResolver


def test_not_found_returns_none():
    resolver = ApplicationResolver()
    assert resolver.locate("NonExistentAppXYZ123") is None


def test_locate_structured_not_found_returns_none():
    resolver = ApplicationResolver()
    assert resolver.locate_structured("NonExistentAppXYZ123") is None


def test_locate_structured_found_returns_dict():
    resolver = ApplicationResolver()
    result = resolver.locate_structured("Finder")
    assert result is not None
    assert result["found"] is True
    assert "path" in result
    assert Path(result["path"]).name == "Finder.app"


def test_permission_error_returns_none(tmp_path: Path, monkeypatch):
    """A .app entry that raises PermissionError on iterdir is treated as None."""
    fake_app = tmp_path / "Blocked.app"
    fake_app.mkdir()
    (fake_app / "Contents").mkdir()

    monkeypatch.setattr(ApplicationResolver, "ROOTS", (tmp_path,))

    real_iterdir = Path.iterdir

    def deny(self):
        if self == fake_app:
            raise PermissionError("denied")
        return real_iterdir(self)

    monkeypatch.setattr(Path, "iterdir", deny)

    resolver = ApplicationResolver()
    assert resolver.locate("Blocked") is None
    assert resolver.locate_structured("Blocked") is None


def test_non_app_entry_returns_none(tmp_path: Path, monkeypatch):
    """A plain file (non-.app bundle) must not resolve as an application."""
    (tmp_path / "NotAnApp.app").write_text("not a bundle", encoding="utf-8")
    monkeypatch.setattr(ApplicationResolver, "ROOTS", (tmp_path,))

    resolver = ApplicationResolver()
    assert resolver.locate("NotAnApp") is None
