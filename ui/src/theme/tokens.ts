/**
 * 设计令牌（T-M6-01）。
 *
 * 规则：部件不写字面量颜色/圆角/时长，只用 `var(--ds-*)` 或本文件的常量。
 * 后端 `src/app/theme.rs` 是唯一真源，这里只是「把配置展开成 CSS 变量」的投影，
 * 两边的预设色板必须一致（改一边就改另一边）。
 */

export type Preset = "light" | "dark" | "glass" | "contrast" | "custom";

export interface MotionConfig {
  scaleCurve: "spring" | "ease" | "linear";
  scaleFactor: number;
  islandDuration: number;
  transition: number;
  reduceMotion: boolean;
}

export interface Theme {
  preset: Preset;
  primary: string;
  accent: string;
  background: string;
  text: string;
  textMuted: string;
  blur: number;
  opacity: number;
  radius: number;
  shadow: number;
  motion: MotionConfig;
}

/** 间距阶（手册要求 4/8/12/16/24/32/48）。 */
export const SPACE = { xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32, huge: 48 } as const;

/** 圆角档（与后端 `ThemeConfig::normalized` 的 8/12/16/24 分档对应）。 */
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

/** 四套内置主题（T-M6-02），必须与 `ThemeConfig::from_preset` 完全一致。 */
export const PRESETS: Record<Exclude<Preset, "custom">, Theme> = {
  light: {
    preset: "light",
    primary: "#ffffff",
    accent: "#0a84ff",
    background: "#f5f5f7",
    text: "#1c1c1e",
    textMuted: "#6b6b70",
    blur: 0,
    opacity: 92,
    radius: 16,
    shadow: 18,
    motion: {
      scaleCurve: "spring",
      scaleFactor: 1.5,
      islandDuration: 260,
      transition: 180,
      reduceMotion: false,
    },
  },
  dark: {
    preset: "dark",
    primary: "#1c1c1e",
    accent: "#0a84ff",
    background: "#15171c",
    text: "#e6e8ee",
    textMuted: "#9aa3b5",
    blur: 0,
    opacity: 94,
    radius: 16,
    shadow: 30,
    motion: {
      scaleCurve: "spring",
      scaleFactor: 1.5,
      islandDuration: 260,
      transition: 180,
      reduceMotion: false,
    },
  },
  glass: {
    preset: "glass",
    primary: "#ffffff",
    accent: "#5e9bff",
    background: "#22262e",
    text: "#f2f5fa",
    textMuted: "#b6c0d4",
    blur: 72,
    opacity: 68,
    radius: 20,
    shadow: 40,
    motion: {
      scaleCurve: "spring",
      scaleFactor: 1.5,
      islandDuration: 260,
      transition: 180,
      reduceMotion: false,
    },
  },
  contrast: {
    preset: "contrast",
    primary: "#000000",
    accent: "#ffd60a",
    background: "#000000",
    text: "#ffffff",
    textMuted: "#d7d7d7",
    blur: 0,
    opacity: 100,
    radius: 8,
    shadow: 0,
    motion: {
      scaleCurve: "linear",
      scaleFactor: 1.2,
      islandDuration: 120,
      transition: 60,
      reduceMotion: false,
    },
  },
};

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
  return {
    "--ds-color-primary": t.primary,
    "--ds-color-accent": t.accent,
    "--ds-color-bg": t.background,
    "--ds-color-bg-alpha": withAlpha(t.background, opacity),
    "--ds-color-text": t.text,
    "--ds-color-text-muted": t.textMuted,
    "--ds-color-line": withAlpha(t.text, 0.12),
    "--ds-color-hover": withAlpha(t.text, 0.08),
    "--ds-color-active": withAlpha(t.accent, 0.18),
    // 面板层：在背景上叠一点文字色。用 color-mix 而不是预算好两组 hex，
    // 这样用户改背景色时面板自动跟着走（WebView2/Chromium 111+ 支持）。
    "--ds-color-surface": `color-mix(in srgb, ${t.background} 94%, ${t.text})`,
    "--ds-color-surface-2": `color-mix(in srgb, ${t.background} 88%, ${t.text})`,
    "--ds-color-surface-3": `color-mix(in srgb, ${t.background} 78%, ${t.text})`,
    "--ds-color-on-accent": "#ffffff",
    "--ds-color-danger": "#ff5d5d",
    "--ds-color-danger-bg": withAlpha("#ff5d5d", 0.16),
    "--ds-color-ok": "#4cd97b",
    "--ds-color-warn": "#ff9f0a",

    "--ds-blur": `${Math.round((t.blur / 100) * 28)}px`,
    "--ds-opacity": String(opacity),

    "--ds-radius-sm": `${RADIUS.sm}px`,
    "--ds-radius": `${t.radius}px`,
    "--ds-radius-lg": `${t.radius + 8}px`,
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
export function applyTheme(t: Theme) {
  if (typeof document === "undefined") return;
  const vars = cssVars(t);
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
