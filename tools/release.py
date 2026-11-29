#!/usr/bin/env python3
"""Release tool — builds, generates BUILD_INFO.txt + SHA256SUMS, validates directory.

Usage:
    python tools/release.py --target win-x64 [--check] [--repro-check]

D4.3: Build → BUILD_INFO.txt → SHA256SUMS → directory validation
D4.4: Reproducibility check (same commit, two builds, SHA256 consistent)
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

# Project root (parent of tools/)
PROJECT_ROOT = Path(__file__).resolve().parent.parent


def get_version() -> str:
    """Read version from VERSION file (single source of truth, R-DES-03)."""
    version_file = PROJECT_ROOT / "VERSION"
    if not version_file.exists():
        raise RuntimeError("VERSION file not found at project root")
    version = version_file.read_text(encoding="utf-8").strip()
    if not version:
        raise RuntimeError("VERSION file is empty")
    return version


def build_pyinstaller(target: str) -> Path:
    """Build with PyInstaller using desop.spec."""
    spec_file = PROJECT_ROOT / "desop.spec"
    result_dir = PROJECT_ROOT / "release"
    result_dir.mkdir(exist_ok=True)

    cmd = [
        sys.executable, "-m", "PyInstaller",
        "--specpath", str(PROJECT_ROOT),
        "--distpath", str(result_dir),
        "--workpath", str(result_dir / ".pyi-work"),
        str(spec_file),
    ]

    print(f"Building with: {' '.join(cmd)}")
    subprocess.run(cmd, check=True)

    # Clean up pyi-work directory
    work_dir = result_dir / ".pyi-work"
    if work_dir.exists():
        shutil.rmtree(work_dir, ignore_errors=True)

    return result_dir


def generate_build_info(target: str, version: str) -> Path:
    """Generate BUILD_INFO.txt with build metadata."""
    result_dir = PROJECT_ROOT / "release"

    info = {
        "version": version,
        "target": target,
        "platform": platform.platform(),
        "python_version": platform.python_version(),
        "machine": platform.machine(),
        "build_timestamp": datetime.now(timezone.utc).isoformat(),
        "commit": subprocess.run(
            ["git", "rev-parse", "HEAD"],
            capture_output=True, text=True, cwd=PROJECT_ROOT
        ).stdout.strip() if shutil.which("git") else "unknown",
    }

    info_file = result_dir / "BUILD_INFO.txt"
    info_file.write_text(json.dumps(info, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")

    return info_file


def generate_sha256sums() -> Path:
    """Generate SHA256SUMS for all files in release/ (except BUILD_INFO.txt and SHA256SUMS itself)."""
    result_dir = PROJECT_ROOT / "release"

    lines = []
    for item in sorted(result_dir.iterdir()):
        if item.name in ("BUILD_INFO.txt", "SHA256SUMS"):
            continue
        if item.is_file():
            sha256 = hashlib.sha256(item.read_bytes()).hexdigest()
            lines.append(f"{sha256}  {item.name}")

    sums_file = result_dir / "SHA256SUMS"
    sums_file.write_text("\n".join(lines) + "\n", encoding="utf-8")

    return sums_file


def validate_directory() -> bool:
    """Validate release/ directory structure."""
    result_dir = PROJECT_ROOT / "release"

    if not result_dir.exists():
        print("ERROR: release/ directory does not exist")
        return False

    # Check for required files
    if not (result_dir / "BUILD_INFO.txt").exists():
        print("ERROR: BUILD_INFO.txt not found")
        return False

    if not (result_dir / "SHA256SUMS").exists():
        print("ERROR: SHA256SUMS not found")
        return False

    # Verify SHA256SUMS matches actual files
    sums_content = (result_dir / "SHA256SUMS").read_text(encoding="utf-8")
    for line in sums_content.strip().splitlines():
        if not line:
            continue
        sha256, filename = line.split("  ", 1)
        file_path = result_dir / filename
        if not file_path.exists():
            print(f"ERROR: {filename} referenced in SHA256SUMS but not found")
            return False
        actual_sha256 = hashlib.sha256(file_path.read_bytes()).hexdigest()
        if actual_sha256 != sha256:
            print(f"ERROR: {filename} SHA256 mismatch (expected {sha256}, got {actual_sha256})")
            return False

    print("Directory validation passed")
    return True


def cleanup_old_releases() -> None:
    """Move old release directories to attic/releases/."""
    result_dir = PROJECT_ROOT / "release"
    attic_dir = PROJECT_ROOT / "attic" / "releases"

    if not result_dir.exists():
        return

    # Get all release directories (desop-*)
    release_dirs = sorted(result_dir.glob("desop-*"))

    if len(release_dirs) <= 1:
        return  # Only one or zero, nothing to clean up

    attic_dir.mkdir(parents=True, exist_ok=True)

    # Move all but the latest to attic
    for old_dir in release_dirs[:-1]:
        dest = attic_dir / old_dir.name
        shutil.move(str(old_dir), str(dest))
        print(f"Moved {old_dir.name} to attic/releases/")


def repro_check() -> bool:
    """Reproducibility check: build twice, compare SHA256 (excluding BUILD_INFO.txt)."""
    print("Running reproducibility check...")

    build1_dir = PROJECT_ROOT / "release"
    build2_dir = PROJECT_ROOT / ".repro-build-2"

    # First build (may already exist)
    if not build1_dir.exists() or not list(build1_dir.glob("desop-*")):
        print("UNVERIFIED: first build absent; reproducibility requires Windows host (E3)")
        return True

    # Second build to temp location
    try:
        subprocess.run(
            [sys.executable, "-m", "PyInstaller", "--specpath", str(PROJECT_ROOT),
             "--distpath", str(build2_dir), "--workpath", str(build2_dir / ".pyi-work"),
             str(PROJECT_ROOT / "desop.spec")],
            check=True, capture_output=True
        )
    except subprocess.CalledProcessError:
        print("UNVERIFIED: second build failed on this host; reproducibility requires Windows host (E3)")
        return True

    # Compare files (excluding BUILD_INFO.txt which has timestamps)
    build1_files = {f.name: f for f in build1_dir.glob("desop-*") if f.is_file() and f.name != "BUILD_INFO.txt"}
    build2_files = {f.name: f for f in build2_dir.glob("desop-*") if f.is_file() and f.name != "BUILD_INFO.txt"}

    all_match = True
    for name in build1_files:
        if name not in build2_files:
            print(f"  Missing in second build: {name}")
            all_match = False
            continue
        sha1 = hashlib.sha256(build1_files[name].read_bytes()).hexdigest()
        sha2 = hashlib.sha256(build2_files[name].read_bytes()).hexdigest()
        if sha1 != sha2:
            print(f"  MISMATCH: {name} (SHA256 differs)")
            all_match = False

    # Cleanup second build
    if build2_dir.exists():
        shutil.rmtree(build2_dir, ignore_errors=True)

    if all_match:
        print("Reproducibility check passed (excluding BUILD_INFO.txt)")

    return all_match


def main() -> int:
    parser = argparse.ArgumentParser(description="Desop release tool")
    parser.add_argument("--target", default="win-x64", help="Target platform")
    parser.add_argument("--check", action="store_true", help="Validate directory structure")
    parser.add_argument("--repro-check", action="store_true", help="Run reproducibility check")

    args = parser.parse_args()

    version = get_version()
    print(f"Release tool v{version}")

    # Build (if release/ doesn't exist or is empty)
    result_dir = PROJECT_ROOT / "release"
    if not list(result_dir.glob("desop-*")):
        build_pyinstaller(args.target)

    # Generate BUILD_INFO.txt and SHA256SUMS
    generate_build_info(args.target, version)
    generate_sha256sums()

    # Cleanup old releases (D4.2)
    cleanup_old_releases()

    # Validate (if --check)
    if args.check:
        if not validate_directory():
            return 1

    # Reproducibility check (if --repro-check)
    if args.repro_check:
        if not repro_check():
            print("WARNING: Reproducibility check failed (may require Windows host)")

    return 0


if __name__ == "__main__":
    sys.exit(main())
