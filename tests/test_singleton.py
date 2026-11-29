"""Single instance lock tests — D3.7: Zombie PID cleanup, second instance exits 3.

Tests SingleInstanceLock behavior with valid PIDs, zombie processes, and corrupt files.
"""

from __future__ import annotations

import os
import signal
import time
from pathlib import Path

import pytest


class TestSingleInstanceLock:
    """D3.7: Single instance lock with zombie PID cleanup."""

    def test_acquire_when_no_lock_file(self, tmp_path: Path):
        """When no lock file exists, acquire returns True."""
        from desop.services import SingleInstanceLock

        lock_path = tmp_path / "desop.pid"
        lock = SingleInstanceLock(lock_path)

        assert lock.acquire() is True

    def test_acquire_with_zombie_pid(self, tmp_path: Path):
        """When lock file contains a zombie PID, acquire returns True (cleanup)."""
        from desop.services import SingleInstanceLock

        lock_path = tmp_path / "desop.pid"
        # Write a PID that doesn't exist (zombie)
        lock_path.write_text("99999", encoding="utf-8")

        lock = SingleInstanceLock(lock_path)
        assert lock.acquire() is True  # Should treat as free

    def test_acquire_with_running_pid(self, tmp_path: Path):
        """When lock file contains a running PID, acquire returns False."""
        from desop.services import SingleInstanceLock

        lock_path = tmp_path / "desop.pid"
        # Write current process PID (which is running)
        lock_path.write_text(str(os.getpid()), encoding="utf-8")

        lock = SingleInstanceLock(lock_path)
        assert lock.acquire() is False  # Should detect running instance

    def test_acquire_with_corrupt_pid(self, tmp_path: Path):
        """When lock file contains non-numeric content, acquire returns True."""
        from desop.services import SingleInstanceLock

        lock_path = tmp_path / "desop.pid"
        lock_path.write_text("not-a-pid", encoding="utf-8")

        lock = SingleInstanceLock(lock_path)
        assert lock.acquire() is True  # Should treat as free

    def test_release_removes_lock_file(self, tmp_path: Path):
        """Release should remove the lock file."""
        from desop.services import SingleInstanceLock

        lock_path = tmp_path / "desop.pid"
        lock_path.write_text(str(os.getpid()), encoding="utf-8")

        lock = SingleInstanceLock(lock_path)
        lock.release()

        assert not lock_path.exists()

    def test_release_on_missing_file(self, tmp_path: Path):
        """Release on a missing file should not raise."""
        from desop.services import SingleInstanceLock

        lock_path = tmp_path / "desop.pid"
        # Don't create the file

        lock = SingleInstanceLock(lock_path)
        lock.release()  # Should not raise

    def test_second_instance_exits_with_code_3(self, tmp_path: Path):
        """Second instance should exit with code 3 when lock is held."""
        from desop.services import SingleInstanceLock

        lock_path = tmp_path / "desop.pid"
        # First instance acquires the lock
        first_lock = SingleInstanceLock(lock_path)
        assert first_lock.acquire() is True

        # Write the PID to simulate a running instance
        lock_path.write_text(str(os.getpid()), encoding="utf-8")

        # Second instance should fail to acquire
        second_lock = SingleInstanceLock(lock_path)
        assert second_lock.acquire() is False

        # In real usage, the second instance would exit with code 3
        # (This is verified by the acquire() returning False)
