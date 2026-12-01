/**
 * 主题类型与两套内置预设（T-M6-02，规格见手册 §6.13）。
 *
 * 真源是后端 `src/app/theme.rs::ThemeConfig::from_preset`；两边色板必须逐字段一致，
 * 改一边就改另一边，否则 `theme_state` 返回的值会和本地预设对不上。
 *
 * §6.13.1：**只有浅色 / 深色两套**。「毛玻璃」「高对比」不再是预设，
 * 降级为参数（`glassStrength`、`contrastBoost`）。
 * §6.13.3：没有 `custom` 预设——是否被改过由 `isModified()` 现算。
 */

export type Preset = "light" | "dark";

export interface MotionConfig {
  scaleCurve: "spring" | "ease" | "linear";
  scaleFactor: number;
  islandDuration: number;
  transition: number;
  reduceMotion: boolean;
}

export interface Theme {
  preset: Preset;
  /** 主色：高亮、选中态、进度条 */
  accent: string;
  /** 强调色：通知红点、警告态 */
  accentAlt: string;
  /** 面板底色 */
  background: string;
  text: string;
  textMuted: string;
  /** 圆角 0–24 */
  cornerRadius: number;
  /** 毛玻璃强度 0–100 */
  glassStrength: number;
  /** 整体透明度 30–100 */
  opacity: number;
  /** 阴影强度 0–100 */
  shadow: number;
  /** 高对比增强 */
  contrastBoost: boolean;
  motion: MotionConfig;
}

const MOTION_DEFAULT: MotionConfig = {
  scaleCurve: "spring",
  scaleFactor: 1.5,
  islandDuration: 260,
  transition: 180,
  reduceMotion: false,
};

/** 两套内置主题（§6.13.1），必须与 `ThemeConfig::from_preset` 完全一致。 */
export const PRESETS: Record<Preset, Theme> = {
  light: {
    preset: "light",
    accent: "#0a84ff",
    accentAlt: "#ff3b30",
    background: "#f5f5f7",
    text: "#1c1c1e",
    textMuted: "#6b6b70",
    cornerRadius: 12,
    glassStrength: 0,
    opacity: 100,
    shadow: 18,
    contrastBoost: false,
    motion: { ...MOTION_DEFAULT },
  },
  dark: {
    preset: "dark",
    accent: "#5b8def",
    accentAlt: "#f85149",
    background: "#1b1e26",
    text: "#e6e8ee",
    textMuted: "#9aa3b5",
    cornerRadius: 12,
    glassStrength: 60,
    opacity: 100,
    shadow: 30,
    contrastBoost: false,
    motion: { ...MOTION_DEFAULT },
  },
};

export const PRESET_KEYS: Preset[] = ["light", "dark"];

/** 与当前预设默认值比对，判断用户是否改过（§6.13.3：不维护 dirty 标记）。 */
export function isModified(t: Theme): boolean {
  const base = PRESETS[t.preset];
  if (!base) return false;
  return (
    t.accent !== base.accent ||
    t.accentAlt !== base.accentAlt ||
    t.background !== base.background ||
    t.text !== base.text ||
    t.textMuted !== base.textMuted ||
    t.cornerRadius !== base.cornerRadius ||
    t.glassStrength !== base.glassStrength ||
    t.opacity !== base.opacity ||
    t.shadow !== base.shadow ||
    t.contrastBoost !== base.contrastBoost
  );
}

/** 后备主题：invoke 失败时用它，保证界面不会因为没颜色而白屏。 */
export const FALLBACK_THEME: Theme = PRESETS.dark;
