"""Design tokens — single source of truth for visual and motion values.

Components must read from here instead of defining their own radii or timing.
Values are deterministic so renderers on different monitors can share one source of truth.

Ported from Go package tokens (attic/go-2026-11/internal/tokens/tokens.go).
"""

from __future__ import annotations

import dataclasses
import json
from pathlib import Path


@dataclasses.dataclass(frozen=True)
class Tokens:
    """Immutable design token set."""

    # Corner radii (pixels)
    radius_small: int = 6
    radius_medium: int = 12
    radius_large: int = 22

    # Spacing (pixels)
    spacing_xs: int = 4
    spacing_sm: int = 8
    spacing_md: int = 12
    spacing_lg: int = 20

    # Visual effects (pixels / 0-255 alpha)
    blur_radius: int = 18
    window_alpha: int = 235
    shadow_alpha: int = 90
    border_light: int = 42

    # Palette (0-255 RGB)
    accent_r: int = 99
    accent_g: int = 186
    accent_b: int = 255

    surface_r: int = 28
    surface_g: int = 30
    surface_b: int = 34

    text_r: int = 244
    text_g: int = 246
    text_b: int = 248

    # Animation (milliseconds)
    animation_fast_ms: int = 120
    animation_norm_ms: int = 220
    animation_slow_ms: int = 380
    frame_interval_ms: int = 16

    # Typography
    font_face: str = "Segoe UI"
    font_title_size: int = 28
    font_body_size: int = 14
    font_small_size: int = 11
    font_symbol_size: int = 20

    # --- Convenience methods (match Go helpers) ---

    def accent_rgb(self) -> tuple[int, int, int]:
        """Return accent colour as (R, G, B) 0-255."""
        return self.accent_r, self.accent_g, self.accent_b

    def surface_rgb(self) -> tuple[int, int, int]:
        """Return surface colour as (R, G, B) 0-255."""
        return self.surface_r, self.surface_g, self.surface_b

    def text_rgb(self) -> tuple[int, int, int]:
        """Return primary text colour as (R, G, B) 0-255."""
        return self.text_r, self.text_g, self.text_b

    # --- Serialization helpers ---

    def to_dict(self) -> dict[str, object]:
        """Serialize tokens to a flat dictionary."""
        return dataclasses.asdict(self)

    @classmethod
    def from_dict(cls, d: dict[str, object]) -> Tokens:
        """Reconstruct Tokens from a dictionary."""
        return cls(**d)


def current() -> Tokens:
    """Return the active token set (singleton-like)."""
    return Tokens()


def load_tokens(path: Path | str) -> Tokens:
    """Load tokens from a JSON file.

    Falls back to default tokens if the file is missing or invalid.
    """
    p = Path(path)
    if not p.exists():
        return current()
    try:
        data = json.loads(p.read_text(encoding="utf-8"))
        return Tokens.from_dict(data)
    except (json.JSONDecodeError, TypeError, KeyError):
        return current()


def save_tokens(tokens: Tokens, path: Path | str) -> None:
    """Save tokens to a JSON file."""
    p = Path(path)
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(json.dumps(tokens.to_dict(), indent=2, ensure_ascii=False), encoding="utf-8")
