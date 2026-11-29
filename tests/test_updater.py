"""Tests for desop updater module (M6-D6.3).

Verifies that `desop update --check` reads remote VERSION,
compares with local version, and reports availability without auto-installing.
"""

from __future__ import annotations

import json
import urllib.error
from pathlib import Path
from unittest.mock import Mock, patch

import pytest

from desop import updater


def test_check_for_update_available() -> None:
    """Update is available when remote version > local version."""
    mock_response = Mock()
    mock_response.read.return_value = b"0.3.0"

    with patch("urllib.request.urlopen", return_value=mock_response):
        result = updater.check_for_update(
            remote_version_url="http://example.com/VERSION",
            local_version="0.2.0",
        )

    assert result["available"] is True
    assert result["current"] == "0.2.0"
    assert result["latest"] == "0.3.0"
    assert "error" not in result


def test_check_for_update_not_available() -> None:
    """No update when remote version <= local version."""
    mock_response = Mock()
    mock_response.read.return_value = b"0.2.0"

    with patch("urllib.request.urlopen", return_value=mock_response):
        result = updater.check_for_update(
            remote_version_url="http://example.com/VERSION",
            local_version="0.2.0",
        )

    assert result["available"] is False
    assert result["current"] == "0.2.0"
    assert result["latest"] == "0.2.0"


def test_check_for_update_json_format() -> None:
    """Handles JSON format response: {"version": "0.3.0"}."""
    mock_response = Mock()
    mock_response.read.return_value = json.dumps({"version": "0.3.0"}).encode()

    with patch("urllib.request.urlopen", return_value=mock_response):
        result = updater.check_for_update(
            remote_version_url="http://example.com/VERSION",
            local_version="0.2.0",
        )

    assert result["available"] is True
    assert result["latest"] == "0.3.0"


def test_check_for_update_server_unreachable() -> None:
    """Returns error when server is unreachable."""
    with patch("urllib.request.urlopen", side_effect=urllib.error.URLError("Connection refused")):
        result = updater.check_for_update(
            remote_version_url="http://example.com/VERSION",
            local_version="0.2.0",
        )

    assert result["available"] is False
    assert "error" in result


def test_version_greater() -> None:
    """Version comparison works correctly."""
    assert updater._version_greater("0.3.0", "0.2.0") is True
    assert updater._version_greater("1.0.0", "0.9.9") is True
    assert updater._version_greater("0.2.0", "0.3.0") is False
    assert updater._version_greater("0.2.0", "0.2.0") is False


def test_version_greater_padded() -> None:
    """Handles version strings with different lengths."""
    assert updater._version_greater("1.0", "0.9.9") is True
    assert updater._version_greater("1.0.0", "1.0") is False


def test_parse_version() -> None:
    """Parses version string into tuple of integers."""
    assert updater.parse_version("0.2.0") == (0, 2, 0)
    assert updater.parse_version("1.0") == (1, 0)
    assert updater.parse_version("1.2.3.4") == (1, 2, 3, 4)


def test_parse_version_invalid() -> None:
    """Handles invalid version strings gracefully."""
    assert updater.parse_version("invalid") == ()
    assert updater.parse_version("") == ()
