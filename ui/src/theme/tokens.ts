/**
 * 设计令牌（T-M6-01）。
 *
 * 规则：部件不写字面量颜色/圆角/时长，只用 `var(--ds-*)` 或本文件的常量。
 * 后端 `src/app/theme.rs` 是唯一真源，这里只是「把配置展开成 CSS 变量」的投影，
 * 两边的预设色板必须一致（改一边就改另一边）。
 */

import type { Theme } from "./themes";

/** 类型与预设已拆到 `./themes`，这里转出以保持既有 import 不变。 */
export type { Preset, MotionConfig, Theme } from "./themes";
export { FALLBACK_THEME, isModified, PRESETS, PRESET_KEYS } from "./themes";


/** 间距阶（手册要求 4/8/12/16/24/32/48）。 */
export const SPACE = { xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32, huge: 48 } as const;

/** 圆角档。注意：用户可调圆角是 0–24 连续值（§6.13.2），这几档只用于固定部件。 */
export const RADIUS = { sm: 8, md: 12, lg: 16, xl: 24 } as const;

/** 字号与行高。 */
export const FONT = {
  caption: 11,
  body: 13,
  title: 15,
  heading: 20,
  display: 28,
  lineHeight: 1.5,
  weightRegular: 400,
  weightMedium: 500,
  weightBold: 600,
} as const;

/** 动效时长默认值（ms）。 */
export const MOTION = { fast: 120, base: 180, slow: 260, slower: 400 } as const;


/** `#rrggbb` / `#rgb` → `rgba(r,g,b,a)`；其它格式原样返回。 */
export function withAlpha(color: string, alpha: number): string {
  const c = color.trim();
  if (!c.startsWith("#")) return c;
  let hex = c.slice(1);
  if (hex.length === 3) hex = hex.split("").map((x) => x + x).join("");
  if (hex.length !== 6) return c;
  const r = parseInt(hex.slice(0, 2), 16);
  const g = parseInt(hex.slice(2, 4), 16);
  const b = parseInt(hex.slice(4, 6), 16);
  return `rgba(${r}, ${g}, ${b}, ${Math.max(0, Math.min(1, alpha))})`;
}

/** 主题 → CSS 变量表。键名统一 `--ds-*`。 */
export function cssVars(t: Theme): Record<string, string> {
  const opacity = Math.max(0.3, Math.min(1, t.opacity / 100));
  const shadow = t.shadow / 100;
  // 高对比：把文字与背景的反差推到极值，边框加粗（§6.13.1 的 contrastBoost）
  const text = t.contrastBoost ? (t.preset === "dark" ? "#ffffff" : "#000000") : t.text;
  const lineAlpha = t.contrastBoost ? 0.34 : 0.12;
  return {
    "--ds-color-accent": t.accent,
    "--ds-color-accent-alt": t.accentAlt,
    "--ds-color-accent-alt-bg": withAlpha(t.accentAlt, 0.16),
    "--ds-color-bg": t.background,
    "--ds-color-bg-alpha": withAlpha(t.background, opacity),
    "--ds-color-text": text,
    "--ds-color-text-muted": t.textMuted,
    "--ds-color-line": withAlpha(text, lineAlpha),
    "--ds-color-hover": withAlpha(text, 0.08),
    "--ds-color-active": withAlpha(t.accent, 0.18),
    // 面板层：在背景上叠一点文字色。用 color-mix 而不是预算好两组 hex，
    // 这样用户改背景色时面板自动跟着走（WebView2/Chromium 111+ 支持）。
    "--ds-color-surface": `color-mix(in srgb, ${t.background} 94%, ${text})`,
    "--ds-color-surface-2": `color-mix(in srgb, ${t.background} 88%, ${text})`,
    "--ds-color-surface-3": `color-mix(in srgb, ${t.background} 78%, ${text})`,
    "--ds-color-on-accent": "#ffffff",
    "--ds-color-primary": `color-mix(in srgb, ${t.background} 94%, ${text})`,
    "--ds-color-danger": t.accentAlt,
    "--ds-color-danger-bg": withAlpha(t.accentAlt, 0.16),
    "--ds-color-ok": "#4cd97b",
    "--ds-color-warn": "#ff9f0a",

    "--ds-blur": `${Math.round((t.glassStrength / 100) * 28)}px`,
    "--ds-glass": String(t.glassStrength / 100),
    "--ds-opacity": String(opacity),

    "--ds-radius-sm": `${RADIUS.sm}px`,
    "--ds-radius": `${t.cornerRadius}px`,
    "--ds-radius-lg": `${t.cornerRadius + 8}px`,
    "--ds-radius-pill": "999px",

    "--ds-shadow": `0 ${Math.round(6 * shadow + 2)}px ${Math.round(24 * shadow + 4)}px rgba(0,0,0,${(
      0.35 * shadow +
      0.05
    ).toFixed(2)})`,
    "--ds-shadow-sm": `0 ${Math.round(3 * shadow + 1)}px ${Math.round(10 * shadow + 2)}px rgba(0,0,0,${(
      0.28 * shadow
    ).toFixed(2)})`,

    "--ds-font-caption": `${FONT.caption}px`,
    "--ds-font-body": `${FONT.body}px`,
    "--ds-font-title": `${FONT.title}px`,
    "--ds-font-heading": `${FONT.heading}px`,
    "--ds-space-xs": `${SPACE.xs}px`,
    "--ds-space-sm": `${SPACE.sm}px`,
    "--ds-space-md": `${SPACE.md}px`,
    "--ds-space-lg": `${SPACE.lg}px`,
    "--ds-space-xl": `${SPACE.xl}px`,

    "--ds-motion-fast": `${t.motion.transition === 0 ? 0 : MOTION.fast}ms`,
    "--ds-motion": `${t.motion.transition}ms`,
    "--ds-motion-island": `${t.motion.islandDuration}ms`,
    "--ds-ease": t.motion.scaleCurve === "linear" ? "linear" : "cubic-bezier(.22,.68,0,1)",
    "--ds-scale-factor": String(t.motion.scaleFactor),
  };
}

/** 把主题写到 `<html>` 上；所有部件靠变量继承。 */
/** 游戏模式（§6.9）：关掉毛玻璃与阴影，把 GPU 让给游戏。 */
let gameMode = false;
let lastTheme: Theme | null = null;

export function setGameMode(on: boolean) {
  if (gameMode === on) return;
  gameMode = on;
  if (lastTheme) applyTheme(lastTheme);
}

export function isGameMode() {
  return gameMode;
}

export function applyTheme(t: Theme) {
  if (typeof document === "undefined") return;
  lastTheme = t;
  const vars = cssVars(t);
  if (gameMode) {
    vars["--ds-blur"] = "0px";
    vars["--ds-glass"] = "0";
    vars["--ds-shadow"] = "none";
    vars["--ds-shadow-sm"] = "none";
  }
  for (const [k, v] of Object.entries(vars)) {
    document.documentElement.style.setProperty(k, v);
  }
  document.documentElement.dataset.preset = t.preset;
  // 浏览器/WebView2 的原生控件（滚动条、输入框）跟着亮暗走
  document.documentElement.style.colorScheme = t.preset === "light" ? "light" : "dark";
}

/** 读一个变量的兜底值：没有主题时（浏览器预览）仍有像样的颜色。 */
export function cssVar(name: string, fallback: string): string {
  if (typeof document === "undefined") return fallback;
  const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
  return v || fallback;
}
