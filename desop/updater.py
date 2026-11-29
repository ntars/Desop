"""Update checker module (M6-D6.3).

Reads remote VERSION from a URL, compares with local version,
and reports whether an update is available (without auto-installing).
"""

from __future__ import annotations

import json
import urllib.error
from pathlib import Path


def check_for_update(
    remote_version_url: str = "https://desop.dev/VERSION",
    local_version: str | None = None,
) -> dict[str, object]:
    """Check for updates by comparing local and remote versions.

    Args:
        remote_version_url: URL to fetch the latest version string.
        local_version: Current installed version (None = read from __init__).

    Returns:
        dict with keys: 'available' (bool), 'current', 'latest', 'url'.
    """
    from . import __version__ as local_ver

    if local_version is None:
        local_version = local_ver

    result: dict[str, object] = {
        "current": local_version,
        "latest": None,
        "available": False,
        "url": remote_version_url,
    }

    try:
        response = urllib.request.urlopen(remote_version_url, timeout=5.0)
        remote_text = response.read().decode("utf-8").strip()

        # Handle JSON format: {"version": "0.3.0"}
        try:
            data = json.loads(remote_text)
            remote_version = data.get("version", remote_text)
        except (json.JSONDecodeError, AttributeError):
            remote_version = remote_text

        result["latest"] = remote_version

        # Compare versions (simple string comparison for now)
        if _version_greater(remote_version, local_version):
            result["available"] = True

    except (OSError, ValueError, urllib.error.URLError):
        result["error"] = "Could not reach update server"

    return result


def _version_greater(remote: str, local: str) -> bool:
    """Compare two version strings. Returns True if remote > local."""
    try:
        remote_parts = [int(x) for x in remote.split(".") if x.isdigit()]
        local_parts = [int(x) for x in local.split(".") if x.isdigit()]

        # Pad shorter list with zeros
        max_len = max(len(remote_parts), len(local_parts))
        remote_parts.extend([0] * (max_len - len(remote_parts)))
        local_parts.extend([0] * (max_len - len(local_parts)))

        return remote_parts > local_parts
    except (ValueError, AttributeError):
        # Fallback: string comparison
        return remote > local


def parse_version(version_str: str) -> tuple[int, ...]:
    """Parse a version string into a tuple of integers."""
    return tuple(int(x) for x in version_str.split(".") if x.isdigit())
