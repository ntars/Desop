"""Logging setup for Desop — structured logging + crash handling.

Provides:
- Structured log format: timestamp, level, module, event, fields
- faulthandler hook for segfaults
- Uncaught exception handler that writes crash-<ts>.log

Usage:
    from desop.logging_setup import setup_logging

    logger = setup_logging()  # Returns a logging.Logger instance
"""

from __future__ import annotations

import faulthandler
import json
import logging
import logging.handlers
import sys
import traceback
from datetime import datetime, timezone
from pathlib import Path


class StructuredFormatter(logging.Formatter):
    """Format log records as structured JSON-like strings.

    Format: {timestamp} {level} {module}: {event} {fields_json}
    """

    def format(self, record: logging.LogRecord) -> str:
        timestamp = datetime.fromtimestamp(record.created, tz=timezone.utc).isoformat()
        level = record.levelname
        module = record.module

        # Build structured fields dict
        extra_fields: dict[str, object] = {}
        for key in ("event", "fields", "error_code"):
            if hasattr(record, key):
                extra_fields[key] = getattr(record, key)

        # Add exception info if present
        if record.exc_info and record.exc_info[0] is not None:
            extra_fields["exception"] = self.formatException(record.exc_info)

        # Format the message
        msg = record.getMessage()

        # Build structured output
        if extra_fields:
            fields_json = json.dumps(extra_fields, ensure_ascii=False)
            return f"{timestamp} {level:8} {module}: {msg} {fields_json}"
        return f"{timestamp} {level:8} {module}: {msg}"


def setup_logging(
    log_dir: str | Path = "logs",
    max_bytes: int = 2 * 1024 * 1024,  # 2 MB
    backup_count: int = 5,
    level: int = logging.INFO,
) -> logging.Logger:
    """Set up structured logging with rotation and crash handling.

    Args:
        log_dir: Directory for log files (default: "logs").
        max_bytes: Maximum size per log file before rotation (default: 2 MB).
        backup_count: Number of rotated files to keep (default: 5).
        level: Minimum log level (default: INFO).

    Returns:
        A configured logging.Logger instance.
    """
    log_path = Path(log_dir)
    log_path.mkdir(parents=True, exist_ok=True)

    # Create logger
    logger = logging.getLogger("desop")
    logger.setLevel(level)

    # Remove existing handlers to avoid duplicates on re-init
    for handler in logger.handlers[:]:
        logger.removeHandler(handler)

    # File handler with rotation
    file_handler = logging.handlers.RotatingFileHandler(
        filename=str(log_path / "desop.log"),
        maxBytes=max_bytes,
        backupCount=backup_count,
        encoding="utf-8",
    )
    file_handler.setFormatter(StructuredFormatter())
    logger.addHandler(file_handler)

    # Console handler (stderr for errors, stdout for info+)
    console_handler = logging.StreamHandler(sys.stderr)
    console_handler.setLevel(logging.WARNING)
    console_handler.setFormatter(StructuredFormatter())
    logger.addHandler(console_handler)

    # Install faulthandler for segfault debugging
    faulthandler.enable()

    # Install uncaught exception handler that writes crash logs
    def _exception_handler(exc_type, exc_value, exc_traceback):
        if issubclass(exc_type, KeyboardInterrupt):
            # Don't handle keyboard interrupts
            sys.__excepthook__(exc_type, exc_value, exc_traceback)
            return

        timestamp = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%S")
        crash_file = log_path / f"crash-{timestamp}.log"

        with open(crash_file, "w", encoding="utf-8") as f:
            f.write(f"Crash Report - {datetime.now(timezone.utc).isoformat()}\n")
            f.write("=" * 60 + "\n\n")
            f.write("".join(traceback.format_exception(exc_type, exc_value, exc_traceback)))
            f.write("\n" + "=" * 60 + "\n")

        # Also log the crash
        logger.critical(
            "Uncaught exception",
            extra={
                "event": "crash",
                "fields": {
                    "type": exc_type.__name__,
                    "value": str(exc_value),
                    "crash_file": str(crash_file),
                },
            },
        )

    sys.excepthook = _exception_handler

    return logger


def log_event(
    logger: logging.Logger,
    event: str,
    level: int = logging.INFO,
    **fields: object,
) -> None:
    """Log a structured event.

    Args:
        logger: The logger instance from setup_logging().
        event: Event name (e.g., "config_loaded", "window_created").
        level: Log level (default: INFO).
        **fields: Additional structured fields to include.
    """
    logger.log(
        level,
        event,
        extra={"event": event, "fields": fields},
    )
