"""Tests for desop.logging_setup — structured logging + crash handling.

Covers:
- D3.4: Structured log format (timestamp/level/module/event/fields)
- D3.5: Log rotation (2 MB, 5 backups)
"""

from __future__ import annotations

import json
import logging
import os
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

import pytest

from desop.logging_setup import setup_logging, log_event


class TestStructuredFormat:
    """D3.4: Verify structured log format."""

    def test_log_file_contains_timestamp(self, tmp_path: Path):
        """Verify log file contains ISO timestamp."""
        logger = setup_logging(log_dir=tmp_path)

        # Write a log entry (goes to file via RotatingFileHandler with StructuredFormatter)
        logger.info("test event", extra={"event": "test_event"})

        # Read the log file (which uses StructuredFormatter)
        log_file = tmp_path / "desop.log"
        content = log_file.read_text(encoding="utf-8")

        # Should contain ISO timestamp
        assert "T" in content  # ISO format contains 'T'

    def test_log_file_contains_level(self, tmp_path: Path):
        """Verify log file contains log level."""
        logger = setup_logging(log_dir=tmp_path)

        # Write a warning (goes to file via RotatingFileHandler with StructuredFormatter)
        logger.warning("test warning", extra={"event": "warn_test"})

        # Read the log file
        log_file = tmp_path / "desop.log"
        content = log_file.read_text(encoding="utf-8")

        assert "WARNING" in content

    def test_log_file_contains_module(self, tmp_path: Path):
        """Verify log file contains module name."""
        logger = setup_logging(log_dir=tmp_path)

        # Write an info (goes to file via RotatingFileHandler with StructuredFormatter)
        logger.info("test module", extra={"event": "module_test"})

        # Read the log file
        log_file = tmp_path / "desop.log"
        content = log_file.read_text(encoding="utf-8")

        # Module name should be in the structured output
        assert "test_logging" in content or "logging_setup" in content

    def test_log_file_contains_fields(self, tmp_path: Path):
        """Verify log file contains structured fields."""
        logger = setup_logging(log_dir=tmp_path)

        # Write with extra fields (goes to file via RotatingFileHandler with StructuredFormatter)
        log_event(logger, "custom_event", key1="val1", key2=42)

        # Read the log file
        log_file = tmp_path / "desop.log"
        content = log_file.read_text(encoding="utf-8")

        # Fields should be in JSON format
        assert "key1" in content


class TestLogRotation:
    """D3.5: Verify log rotation (2 MB, 5 backups)."""

    def test_rotate_defaults_2mb_5backups(self):
        """Manual D3.5 hard values: single file 2 MB, keep 5 backups."""
        import inspect

        sig = inspect.signature(setup_logging)
        assert sig.parameters["max_bytes"].default == 2 * 1024 * 1024
        assert sig.parameters["backup_count"].default == 5

    def test_rotate_creates_backup_files(self, tmp_path: Path):
        """Test that rotation creates .1, .2, ... backup files."""
        logger = setup_logging(
            log_dir=tmp_path,
            max_bytes=1024,  # Small size for testing
            backup_count=3,
        )

        # Write enough data to trigger rotation
        for i in range(200):
            logger.info(f"Log line {i}: " + "x" * 50, extra={"event": "rotation_test"})

        # Check that rotation occurred
        files = list(tmp_path.glob("desop.log*"))
        assert len(files) >= 2, f"Expected rotation files, got: {[f.name for f in files]}"

    def test_rotate_keeps_max_backups(self, tmp_path: Path):
        """Test that only backup_count files are kept."""
        logger = setup_logging(
            log_dir=tmp_path,
            max_bytes=512,  # Very small for testing
            backup_count=2,
        )

        # Write enough to trigger multiple rotations
        for i in range(500):
            logger.info(f"Line {i}: " + "y" * 40, extra={"event": "rotation_test"})

        # Count backup files (excluding current log)
        backup_files = list(tmp_path.glob("desop.log.*"))
        assert len(backup_files) <= 2, f"Expected ≤2 backups, got {len(backup_files)}"

    def test_rotate_deletes_oldest(self, tmp_path: Path):
        """Test that the oldest backup is deleted when limit is reached."""
        logger = setup_logging(
            log_dir=tmp_path,
            max_bytes=256,  # Very small for testing
            backup_count=1,
        )

        # Write enough to trigger multiple rotations
        for i in range(300):
            logger.info(f"Line {i}: " + "z" * 30, extra={"event": "rotation_test"})

        # Should have at most 1 backup file
        backup_files = list(tmp_path.glob("desop.log.*"))
        assert len(backup_files) <= 1, f"Expected ≤1 backup, got {len(backup_files)}"


class TestCrashHandling:
    """Test uncaught exception handler writes crash logs."""

    def test_crash_log_created(self, tmp_path: Path):
        """Test that uncaught exceptions create crash-<ts>.log files."""
        logger = setup_logging(log_dir=tmp_path)

        # Get the excepthook that was installed
        original_excepthook = sys.excepthook

        try:
            # Simulate an uncaught exception by calling the excepthook directly
            raise ValueError("Test crash")
        except Exception:
            exc_type, exc_value, exc_traceback = sys.exc_info()
            original_excepthook(exc_type, exc_value, exc_traceback)

        # Check that a crash log was created
        crash_files = list(tmp_path.glob("crash-*.log"))
        assert len(crash_files) >= 1, f"Expected crash log, got: {[f.name for f in tmp_path.iterdir() if 'crash' in str(f)]}"

    def test_crash_log_contains_traceback(self, tmp_path: Path):
        """Test that crash logs contain traceback information."""
        logger = setup_logging(log_dir=tmp_path)

        # Get the excepthook that was installed
        original_excepthook = sys.excepthook

        try:
            raise RuntimeError("Crash test")
        except Exception:
            exc_type, exc_value, exc_traceback = sys.exc_info()
            original_excepthook(exc_type, exc_value, exc_traceback)

        crash_files = list(tmp_path.glob("crash-*.log"))
        assert len(crash_files) >= 1

        # Read the crash log and verify it contains traceback
        crash_content = crash_files[0].read_text(encoding="utf-8")
        assert "RuntimeError" in crash_content or "Traceback" in crash_content


class TestLogEventHelper:
    """Test the log_event helper function."""

    def test_log_event_basic(self, tmp_path: Path):
        logger = setup_logging(log_dir=tmp_path)

        # Write an event (goes to file via RotatingFileHandler with StructuredFormatter)
        log_event(logger, "test_event", key="value")

        # Read the log file
        log_file = tmp_path / "desop.log"
        content = log_file.read_text(encoding="utf-8")

        assert "test_event" in content


class TestSetupLoggingDefaults:
    """Test default configuration of setup_logging."""

    def test_default_log_level(self, tmp_path: Path):
        logger = setup_logging(log_dir=tmp_path)
        assert logger.level == logging.INFO

    def test_creates_log_directory(self, tmp_path: Path):
        log_dir = tmp_path / "new_logs"
        logger = setup_logging(log_dir=log_dir)

        assert log_dir.exists()
        assert (log_dir / "desop.log").exists()

    def test_returns_logger(self, tmp_path: Path):
        logger = setup_logging(log_dir=tmp_path)

        assert isinstance(logger, logging.Logger)
        assert logger.name == "desop"
