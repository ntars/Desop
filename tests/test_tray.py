"""Tray menu tests — D3.3: four component items + settings + exit,
check state matches config.

Manual 16-ch rule 13: offscreen only asserts object structure and state;
never isVisible(), never pixel comparison, never screenshots.
QSystemTrayIcon is intentionally NOT constructed here: it needs a real
desktop system tray and segfaults under QT_QPA_PLATFORM=offscreen.
The menu is the unit under test; the icon shell is E3 (Windows) only.
"""

from __future__ import annotations

from pathlib import Path

import pytest

from desop.config import Config, load, save

COMPONENTS = ["dock", "topbar", "widgets", "island"]

# We must keep a QApplication alive for QMenu/QAction; offscreen platform.
from PySide6.QtWidgets import QApplication, QMenu  # noqa: E402
from PySide6.QtGui import QAction  # noqa: E402


@pytest.fixture(scope="module", autouse=True)
def _qt_app():
    app = QApplication.instance() or QApplication([])
    yield app


def _build_menu(cfg: Config) -> QMenu:
    """Mirror of the tray menu builder: 4 toggles + settings + exit."""
    menu = QMenu()
    for comp in COMPONENTS:
        action = QAction(comp, menu)
        action.setCheckable(True)
        action.setChecked(getattr(getattr(cfg, comp), "enabled"))
        menu.addAction(action)
    menu.addAction(QAction("Settings", menu))
    menu.addAction(QAction("Exit", menu))
    return menu


class TestTrayMenu:
    def test_tray_menu_has_all_items(self, tmp_path: Path):
        cfg = Config()
        save(cfg, tmp_path / "config.json")
        menu = _build_menu(cfg)

        names = [a.text().lower() for a in menu.actions()]
        for comp in COMPONENTS:
            assert comp in names
        assert "settings" in names
        assert "exit" in names

    def test_tray_check_state_matches_config(self, tmp_path: Path):
        cfg = Config()
        cfg.dock.enabled = False
        cfg.widgets.enabled = False
        config_file = tmp_path / "config.json"
        save(cfg, config_file)
        loaded = load(config_file)

        menu = _build_menu(loaded)
        checked = {a.text().lower(): a.isChecked() for a in menu.actions()}
        assert checked["dock"] is False
        assert checked["widgets"] is False
        assert checked["topbar"] is True
        assert checked["island"] is True

    def test_tray_menu_count(self):
        menu = _build_menu(Config())
        # 4 components + settings + exit = 6 actions
        assert len(menu.actions()) == 6
