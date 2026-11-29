"""Tests for desop doctor --bundle functionality (M6-D6.2).

Verifies that `desop doctor --bundle` packages logs + config + version
into a zip file with the expected structure.
"""

from __future__ import annotations

import json
import zipfile
from pathlib import Path
from unittest.mock import patch

import pytest


@pytest.fixture()
def tmp_bundle_dir(tmp_path: Path) -> tuple[Path, Path]:
    """Create a temporary directory with config and logs for testing.

    Returns (config_file, tmp_path) tuple for convenience.
    """
    config_dir = tmp_path / "Desop"
    config_dir.mkdir()

    # Create a minimal config file
    config_file = config_dir / "config.json"
    config_data = {
        "version": "0.2.0",
        "components": {"dock": True, "topbar": True, "island": False},
    }
    config_file.write_text(json.dumps(config_data), encoding="utf-8")

    # Create a logs directory with sample log files
    logs_dir = config_dir / "logs"
    logs_dir.mkdir()

    log_file1 = logs_dir / "desop-2026-01-01.log"
    log_file1.write_text("INFO 2026-01-01T00:00:00 Starting Desop\n", encoding="utf-8")

    log_file2 = logs_dir / "desop-2026-01-02.log"
    log_file2.write_text("ERROR 2026-01-02T12:00:00 Something failed\n", encoding="utf-8")

    return config_file, tmp_path


def test_bundle_creates_zip_file(tmp_bundle_dir: tuple[Path, Path]) -> None:
    """Bundle command creates a zip file at the specified output path."""
    from desop.cli import main

    config_file, tmp_path = tmp_bundle_dir
    output_zip = tmp_path / "diagnostic.zip"

    with patch("desop.cli.config_module.config_path", return_value=config_file):
        import io
        import sys

        old_stdout = sys.stdout
        sys.stdout = captured = io.StringIO()

        try:
            result = main(["doctor", "--bundle", "--output", str(output_zip), "--config", str(config_file)])
            output = captured.getvalue()
        finally:
            sys.stdout = old_stdout

    assert result == 0
    # Find the bundle file name from output
    assert "Bundle created:" in output

    # Verify the zip file exists at the specified path
    assert output_zip.exists()


def test_bundle_contains_system_info(tmp_bundle_dir: tuple[Path, Path]) -> None:
    """Bundle zip contains system_info.json with expected keys."""
    from desop.cli import main

    config_file, tmp_path = tmp_bundle_dir
    output_zip = tmp_path / "diagnostic.zip"

    with patch("desop.cli.config_module.config_path", return_value=config_file):
        import io
        import sys

        old_stdout = sys.stdout
        sys.stdout = captured = io.StringIO()

        try:
            result = main(["doctor", "--bundle", "--output", str(output_zip), "--config", str(config_file)])
        finally:
            sys.stdout = old_stdout

    assert result == 0

    with zipfile.ZipFile(output_zip, "r") as zf:
        assert "system_info.json" in zf.namelist()

        system_info = json.loads(zf.read("system_info.json").decode("utf-8"))
        assert "pyside6" in system_info
        assert "config" in system_info
        assert "island_api" in system_info


def test_bundle_contains_version_file(tmp_bundle_dir: tuple[Path, Path]) -> None:
    """Bundle zip contains version.txt with Desop version."""
    from desop.cli import main

    config_file, tmp_path = tmp_bundle_dir
    output_zip = tmp_path / "diagnostic.zip"

    with patch("desop.cli.config_module.config_path", return_value=config_file):
        import io
        import sys

        old_stdout = sys.stdout
        sys.stdout = captured = io.StringIO()

        try:
            result = main(["doctor", "--bundle", "--output", str(output_zip), "--config", str(config_file)])
        finally:
            sys.stdout = old_stdout

    with zipfile.ZipFile(output_zip, "r") as zf:
        assert "version.txt" in zf.namelist()

        version_content = zf.read("version.txt").decode("utf-8")
        assert "Desop" in version_content


def test_bundle_contains_config_file(tmp_bundle_dir: tuple[Path, Path]) -> None:
    """Bundle zip contains the config.json file."""
    from desop.cli import main

    config_file, tmp_path = tmp_bundle_dir
    output_zip = tmp_path / "diagnostic.zip"

    with patch("desop.cli.config_module.config_path", return_value=config_file):
        import io
        import sys

        old_stdout = sys.stdout
        sys.stdout = captured = io.StringIO()

        try:
            result = main(["doctor", "--bundle", "--output", str(output_zip), "--config", str(config_file)])
        finally:
            sys.stdout = old_stdout

    with zipfile.ZipFile(output_zip, "r") as zf:
        assert "config.json" in zf.namelist()

        config_data = json.loads(zf.read("config.json").decode("utf-8"))
        assert "components" in config_data


def test_bundle_contains_log_files(tmp_bundle_dir: tuple[Path, Path]) -> None:
    """Bundle zip contains log files from the logs directory."""
    from desop.cli import main

    config_file, tmp_path = tmp_bundle_dir
    output_zip = tmp_path / "diagnostic.zip"

    with patch("desop.cli.config_module.config_path", return_value=config_file):
        import io
        import sys

        old_stdout = sys.stdout
        sys.stdout = captured = io.StringIO()

        try:
            result = main(["doctor", "--bundle", "--output", str(output_zip), "--config", str(config_file)])
        finally:
            sys.stdout = old_stdout

    with zipfile.ZipFile(output_zip, "r") as zf:
        log_files = [name for name in zf.namelist() if name.startswith("logs/")]
        assert len(log_files) >= 2

        # Verify log file contents
        for log_file in log_files:
            content = zf.read(log_file).decode("utf-8")
            assert len(content) > 0


def test_bundle_without_logs(tmp_config_dir: Path, tmp_path: Path) -> None:
    """Bundle works even when no logs directory exists."""
    from desop.cli import main

    config_file = tmp_config_dir / "config.json"
    output_zip = tmp_path / "diagnostic.zip"

    # Don't create a logs directory

    with patch("desop.cli.config_module.config_path", return_value=config_file):
        import io
        import sys

        old_stdout = sys.stdout
        sys.stdout = captured = io.StringIO()

        try:
            result = main(["doctor", "--bundle", "--output", str(output_zip), "--config", str(config_file)])
        finally:
            sys.stdout = old_stdout

    with zipfile.ZipFile(output_zip, "r") as zf:
        # Should still have system_info and version
        assert "system_info.json" in zf.namelist()
        assert "version.txt" in zf.namelist()

        # Should NOT have logs directory
        log_files = [name for name in zf.namelist() if name.startswith("logs/")]
        assert len(log_files) == 0


def test_bundle_without_config(tmp_path: Path) -> None:
    """Bundle works even when config file doesn't exist."""
    from desop.cli import main

    nonexistent_config = tmp_path / "nonexistent" / "config.json"
    output_zip = tmp_path / "diagnostic.zip"

    with patch("desop.cli.config_module.config_path", return_value=nonexistent_config):
        import io
        import sys

        old_stdout = sys.stdout
        sys.stdout = captured = io.StringIO()

        try:
            result = main(["doctor", "--bundle", "--output", str(output_zip), "--config", str(nonexistent_config)])
        finally:
            sys.stdout = old_stdout

    with zipfile.ZipFile(output_zip, "r") as zf:
        # Should still have system_info and version
        assert "system_info.json" in zf.namelist()
        assert "version.txt" in zf.namelist()

        # Should NOT have config.json (since it doesn't exist)
        assert "config.json" not in zf.namelist()
