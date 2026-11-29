"""Tests for desop.tokens module — design token consistency.

Verifies that Python tokens match Go reference values exactly,
that Current() is stable across calls, and that serialization round-trips work.
"""

from __future__ import annotations

import json
import tempfile
from pathlib import Path

import pytest

from desop.tokens import Tokens, current, load_tokens, save_tokens


class TestDefaultValues:
    """Verify Python defaults match Go tokens exactly."""

    def test_radii(self):
        t = Tokens()
        assert t.radius_small == 6
        assert t.radius_medium == 12
        assert t.radius_large == 22

    def test_spacing(self):
        t = Tokens()
        assert t.spacing_xs == 4
        assert t.spacing_sm == 8
        assert t.spacing_md == 12
        assert t.spacing_lg == 20

    def test_visual_effects(self):
        t = Tokens()
        assert t.blur_radius == 18
        assert t.window_alpha == 235
        assert t.shadow_alpha == 90
        assert t.border_light == 42

    def test_palette(self):
        t = Tokens()
        assert (t.accent_r, t.accent_g, t.accent_b) == (99, 186, 255)
        assert (t.surface_r, t.surface_g, t.surface_b) == (28, 30, 34)
        assert (t.text_r, t.text_g, t.text_b) == (244, 246, 248)

    def test_animation(self):
        t = Tokens()
        assert t.animation_fast_ms == 120
        assert t.animation_norm_ms == 220
        assert t.animation_slow_ms == 380
        assert t.frame_interval_ms == 16

    def test_typography(self):
        t = Tokens()
        assert t.font_face == "Segoe UI"
        assert t.font_title_size == 28
        assert t.font_body_size == 14
        assert t.font_small_size == 11
        assert t.font_symbol_size == 20


class TestStability:
    """Tokens must be identical across calls (deterministic)."""

    def test_current_is_stable(self):
        a = current()
        b = current()
        assert a == b

    def test_current_equals_default(self):
        default = Tokens()
        active = current()
        assert default == active


class TestHelpers:
    """RGB helper methods match Go helpers."""

    def test_accent_rgb(self):
        assert current().accent_rgb() == (99, 186, 255)

    def test_surface_rgb(self):
        assert current().surface_rgb() == (28, 30, 34)

    def test_text_rgb(self):
        assert current().text_rgb() == (244, 246, 248)


class TestSerialization:
    """to_dict / from_dict round-trip preserves all values."""

    def test_round_trip(self):
        original = Tokens(
            radius_small=10,
            spacing_md=24,
            accent_r=255,
            font_title_size=32,
        )
        restored = Tokens.from_dict(original.to_dict())
        assert restored == original

    def test_to_dict_contains_all_fields(self):
        d = current().to_dict()
        expected_keys = {
            "radius_small", "radius_medium", "radius_large",
            "spacing_xs", "spacing_sm", "spacing_md", "spacing_lg",
            "blur_radius", "window_alpha", "shadow_alpha", "border_light",
            "accent_r", "accent_g", "accent_b",
            "surface_r", "surface_g", "surface_b",
            "text_r", "text_g", "text_b",
            "animation_fast_ms", "animation_norm_ms", "animation_slow_ms", "frame_interval_ms",
            "font_face", "font_title_size", "font_body_size", "font_small_size", "font_symbol_size",
        }
        assert set(d.keys()) == expected_keys


class TestPersistence:
    """load_tokens / save_tokens work correctly."""

    def test_save_and_load(self, tmp_path: Path):
        tokens = Tokens(accent_r=200, font_title_size=40)
        path = tmp_path / "tokens.json"
        save_tokens(tokens, path)

        loaded = load_tokens(path)
        assert loaded.accent_r == 200
        assert loaded.font_title_size == 40

    def test_load_missing_file(self, tmp_path: Path):
        result = load_tokens(tmp_path / "nonexistent.json")
        assert result == current()

    def test_load_invalid_json(self, tmp_path: Path):
        path = tmp_path / "bad.json"
        path.write_text("not valid json {{{")
        result = load_tokens(path)
        assert result == current()

    def test_load_missing_keys_fallback(self, tmp_path: Path):
        path = tmp_path / "partial.json"
        path.write_text(json.dumps({"accent_r": 100}))
        result = load_tokens(path)
        assert result.accent_r == 100
        # Other fields should be defaults
        assert result.radius_small == 6
