"""Pytest configuration and shared fixtures for Desop tests."""

from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path
from typing import Generator

import pytest


def env_fail(msg: str) -> None:
    """Environment-not-ready failure (手册 6.2): emit ENV line and exit 2."""
    print(f"ENV: {msg}", file=sys.stderr)
    raise SystemExit(2)


@pytest.fixture()
def tmp_config_dir(tmp_path: Path) -> Generator[Path, None, None]:
    """Provide a temporary directory for config file operations."""
    yield tmp_path


@pytest.fixture()
def sample_config_json() -> str:
    """Provide a valid config.json string for testing."""
    return json.dumps(
        {
            "schema_version": 1,
            "dock": {"enabled": True, "magnification": True, "icon_size": 52},
            "topbar": {"enabled": True, "show_clock": True, "show_volume": False},
            "widgets": {
                "items": [
                    {"id": "clock", "kind": "clock"},
                    {"id": "weather", "kind": "weather"},
                    {"id": "music", "kind": "media"},
                    {"id": "system", "kind": "system"},
                ],
                "snap_to_grid": True,
            },
            "island": {"enabled": True, "local_api": True, "port": 17890},
            "appearance": {"glass_opacity": 0.85, "theme": "auto"},
            "wallpaper": {"path": "", "fit": "cover"},
        }
    )


@pytest.fixture()
def valid_config_path(tmp_config_dir: Path, sample_config_json: str) -> Path:
    """Write a valid config.json to tmp dir and return path."""
    path = tmp_config_dir / "config.json"
    path.write_text(sample_config_json)
    return path


@pytest.fixture()
def invalid_config_path(tmp_config_dir: Path) -> Path:
    """Write an invalid (truncated JSON) config.json and return path."""
    path = tmp_config_dir / "config_invalid.json"
    path.write_text('{"schema_version": 1, "dock": {')  # truncated
    return path


@pytest.fixture()
def missing_config_path(tmp_config_dir: Path) -> Path:
    """Return a path to a non-existent config file."""
    return tmp_config_dir / "nonexistent.json"
