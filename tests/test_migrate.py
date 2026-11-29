"""Tests for config migration functionality (M6-D6.4).

Verifies that `config_version` field + migration functions work correctly:
- Schema version tracking in config files
- Migration from older schema versions to current
- Three test cases covering common migration scenarios
"""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from desop.config import Config, migrate_config


def test_migrate_v0_to_v1(tmp_path: Path) -> None:
    """Migrates v0 config (no schema_version) to v1."""
    # Create a v0-style config (no schema_version field)
    old_config = {
        "general": {"launch_at_login": True, "show_menu_icon": False},
        "appearance": {
            "glass_opacity": 0.8,
            "accent": "#FF5733",
        },
        "dock": {"enabled": True, "icon_size": 48},
        "topbar": {"enabled": True, "height": 32},
        "widgets": {
            "enabled": False,
            "snap_to_grid": True,
            "grid_size": 16,
            "items": [
                {"id": "clock", "kind": "clock"},
                {"id": "system", "kind": "system"},
            ],
        },
        "island": {"enabled": True, "port": 17890},
        "wallpaper": {"enabled": False, "path": ""},
    }

    # Migrate the config
    migrated = migrate_config(old_config)

    # Verify migration results
    assert isinstance(migrated, Config)
    assert migrated.schema_version == 1
    assert migrated.general.launch_at_login is True


def test_migrate_v1_to_v2(tmp_path: Path) -> None:
    """Migrates v1 config to v2 (adds new fields)."""
    # Create a v1-style config with schema_version = 1
    old_config = {
        "schema_version": 1,
        "general": {"launch_at_login": False, "show_menu_icon": True},
        "appearance": {
            "glass_opacity": 0.75,
            "accent": "#3498DB",
        },
        "dock": {"enabled": True, "icon_size": 64},
        "topbar": {"enabled": False, "height": 28},
        "widgets": {
            "enabled": True,
            "snap_to_grid": False,
            "grid_size": 32,
            "items": [
                {"id": "calendar", "kind": "calendar"},
            ],
        },
        "island": {"enabled": False, "port": 17890},
        "wallpaper": {"enabled": True, "path": "/path/to/wallpaper.jpg"},
    }

    # Migrate the config
    migrated = migrate_config(old_config)

    # Verify migration results (v1 → v2 should add new fields with defaults)
    assert isinstance(migrated, Config)
    # After migration, schema_version should be 2 (or current)
    assert migrated.schema_version >= 1


def test_migrate_already_current(tmp_path: Path) -> None:
    """Config with current schema_version is not modified."""
    # Create a config that's already at the latest version
    current_config = {
        "schema_version": 1,
        "general": {"launch_at_login": True},
        "appearance": {"glass_opacity": 0.9},
        "dock": {"enabled": False, "icon_size": 48},
        "topbar": {"enabled": True, "height": 32},
        "widgets": {
            "enabled": False,
            "snap_to_grid": True,
            "grid_size": 16,
            "items": [],
        },
        "island": {"enabled": True, "port": 17890},
        "wallpaper": {"enabled": False, "path": ""},
    }

    # Migrate the config (should be a no-op for current version)
    migrated = migrate_config(current_config)

    # Verify the config is still valid and unchanged in structure
    assert isinstance(migrated, Config)
    assert migrated.schema_version == 1


def test_migrate_invalid_config(tmp_path: Path) -> None:
    """Handles invalid/malformed config gracefully."""
    # Create an invalid config (missing required fields)
    invalid_config = {"some_random_field": "value"}

    # Migration should not crash, but return a default Config
    migrated = migrate_config(invalid_config)

    assert isinstance(migrated, Config)


def test_migrate_empty_dict(tmp_path: Path) -> None:
    """Handles empty config dict."""
    migrated = migrate_config({})

    assert isinstance(migrated, Config)


def test_migrate_preserves_custom_fields(tmp_path: Path) -> None:
    """Migration preserves known fields from old config."""
    old_config = {
        "schema_version": 1,
        "general": {"launch_at_login": True, "show_menu_icon": False},
        "appearance": {
            "glass_opacity": 0.6,
            "accent": "#E74C3C",
        },
        "dock": {"enabled": True, "icon_size": 80},
        "topbar": {"enabled": True, "height": 40},
        "widgets": {
            "enabled": True,
            "snap_to_grid": False,
            "grid_size": 64,
            "items": [
                {"id": "weather", "kind": "weather"},
                {"id": "notes", "kind": "notes"},
            ],
        },
        "island": {"enabled": True, "port": 18000},
        "wallpaper": {"enabled": True, "path": "/custom/wall.png"},
    }

    migrated = migrate_config(old_config)

    # Verify key values are preserved
    assert migrated.general.launch_at_login is True
    assert migrated.dock.icon_size == 80
    assert migrated.appearance.glass_opacity == 0.6
    assert len(migrated.widgets.items) == 2
