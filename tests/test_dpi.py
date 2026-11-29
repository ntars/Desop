"""DPI conversion tests — D3.2: px_for_dpi(px, dpi) pure function.

Verifies that pixel-to-point conversion is deterministic and correct.
"""

from __future__ import annotations

import pytest

from desop.layout import px_for_dpi


class TestPxForDpi:
    """Verify px_for_dpi is a pure function with correct behavior."""

    def test_72_dpi_no_conversion(self):
        """At 72 DPI, pixels equal points (no conversion)."""
        assert px_for_dpi(100) == 100.0
        assert px_for_dpi(200, 72) == 200.0

    def test_high_dpi_conversion(self):
        """At 144 DPI (2x), pixels should be halved to points."""
        assert px_for_dpi(144, 144) == 72.0
        assert px_for_dpi(288, 144) == 144.0

    def test_low_dpi_conversion(self):
        """At 36 DPI (0.5x), pixels should be doubled to points."""
        assert px_for_dpi(36, 36) == 72.0
        assert px_for_dpi(18, 36) == 36.0

    def test_stability_across_calls(self):
        """px_for_dpi is deterministic (same input → same output)."""
        a = px_for_dpi(100, 96)
        b = px_for_dpi(100, 96)
        assert a == b

    def test_zero_pixels(self):
        """Zero pixels should always return zero."""
        assert px_for_dpi(0) == 0.0
        assert px_for_dpi(0, 144) == 0.0

    def test_fractional_pixels(self):
        """Fractional pixels should be preserved."""
        result = px_for_dpi(10.5, 96)
        assert abs(result - 7.875) < 0.01  # 10.5 * (72/96) = 7.875

    def test_negative_pixels(self):
        """Negative pixels should be preserved (for positioning)."""
        assert px_for_dpi(-50, 72) == -50.0
        assert px_for_dpi(-100, 144) == -50.0
