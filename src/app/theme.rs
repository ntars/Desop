//! 主题系统（M6）。T-M6-01..06。
//!
//! 令牌分两层：
//! 1. **Rust 侧** `ThemeConfig` 是唯一真源，落盘、能被设置界面改、能被快照复制；
//! 2. **前端** `ui/src/theme/tokens.ts` 把配置展开成 CSS 变量（`--ds-*`），
//!    部件只引用变量，不写字面量。
//!
//! 为什么不把 CSS 变量算在 Rust 里直接注入：颜色要在多窗口间同步，
//! 走 `theme:change` 事件让每个窗口自己 `applyTheme` 更省一次 IPC 往返。

use serde::{Deserialize, Serialize};

/// 内置主题（T-M6-02）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Light,
    #[default]
    Dark,
    Glass,
    Contrast,
    /// 用户手动调过色，不再等于任何内置主题
    Custom,
}

impl Preset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::Glass => "glass",
            Self::Contrast => "contrast",
            Self::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "light" => Self::Light,
            "dark" => Self::Dark,
            "glass" => Self::Glass,
            "contrast" => Self::Contrast,
            "custom" => Self::Custom,
            _ => return None,
        })
    }

    pub const ALL: [Preset; 4] = [Self::Light, Self::Dark, Self::Glass, Self::Contrast];
}

/// 动效配置（T-M6-06）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MotionConfig {
    /// spring | ease | linear —— Dock 图标放大曲线
    pub scale_curve: String,
    /// 1.0–2.5
    pub scale_factor: f64,
    /// 灵动岛形变时长（ms，80–1000）
    pub island_duration: u32,
    /// 通用过渡时长（ms，0–600）
    pub transition: u32,
    /// 是否尊重「减少动态效果」（R-DES 无障碍）
    pub reduce_motion: bool,
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            scale_curve: "spring".into(),
            scale_factor: 1.5,
            island_duration: 260,
            transition: 180,
            reduce_motion: false,
        }
    }
}

impl MotionConfig {
    pub fn normalized(mut self) -> Self {
        if !["spring", "ease", "linear"].contains(&self.scale_curve.as_str()) {
            self.scale_curve = "spring".into();
        }
        self.scale_factor = self.scale_factor.clamp(1.0, 2.5);
        self.island_duration = self.island_duration.clamp(80, 1000);
        self.transition = self.transition.clamp(0, 600);
        if self.reduce_motion {
            // 减少动效：过渡归零、岛形变压到最短
            self.transition = 0;
            self.island_duration = 80;
        }
        self
    }
}

/// 完整主题配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemeConfig {
    pub preset: Preset,
    /// 主色（界面底色块）
    pub primary: String,
    /// 强调色（按钮/选中/焦点）
    pub accent: String,
    /// 部件背景
    pub background: String,
    /// 文字色
    pub text: String,
    /// 次要文字色
    pub text_muted: String,
    /// 毛玻璃强度 0–100（T-M6-04）
    pub blur: u32,
    /// 整体透明度 30–100（百分比）
    pub opacity: u32,
    /// 圆角半径 8/12/16/24（T-M6-05）
    pub radius: u32,
    /// 阴影强度 0–100（T-M6-05）
    pub shadow: u32,
    pub motion: MotionConfig,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::from_preset(Preset::Dark)
    }
}

impl ThemeConfig {
    /// 四套内置主题的色板（T-M6-02）。
    pub fn from_preset(p: Preset) -> Self {
        let (primary, accent, background, text, text_muted, blur, opacity, radius, shadow) = match p
        {
            Preset::Light => (
                "#ffffff", "#0a84ff", "#f5f5f7", "#1c1c1e", "#6b6b70", 0, 92, 16, 18,
            ),
            Preset::Dark => (
                "#1c1c1e", "#0a84ff", "#15171c", "#e6e8ee", "#9aa3b5", 0, 94, 16, 30,
            ),
            Preset::Glass => (
                "#ffffff", "#5e9bff", "#22262e", "#f2f5fa", "#b6c0d4", 72, 68, 20, 40,
            ),
            Preset::Contrast => (
                "#000000", "#ffd60a", "#000000", "#ffffff", "#d7d7d7", 0, 100, 8, 0,
            ),
            // 自定义沿用深色底，具体值由调用方覆盖
            Preset::Custom => return Self::default().with_preset(Preset::Custom),
        };
        Self {
            preset: p,
            primary: primary.into(),
            accent: accent.into(),
            background: background.into(),
            text: text.into(),
            text_muted: text_muted.into(),
            blur,
            opacity,
            radius,
            shadow,
            motion: MotionConfig::default(),
        }
    }

    fn with_preset(mut self, p: Preset) -> Self {
        self.preset = p;
        self
    }

    /// 夹范围 + 颜色格式校验。非法颜色退回当前预设的默认值，不整块拒绝。
    pub fn normalized(mut self) -> Self {
        let fallback = Self::from_preset(if self.preset == Preset::Custom {
            Preset::Dark
        } else {
            self.preset
        });
        // 逐个取（不能在同一个数组字面量里同时可变与不可变借用 self）
        macro_rules! fix {
            ($field:ident) => {
                if !valid_color(&self.$field) {
                    self.$field = fallback.$field.clone();
                }
            };
        }
        fix!(primary);
        fix!(accent);
        fix!(background);
        fix!(text);
        fix!(text_muted);
        self.blur = self.blur.min(100);
        self.opacity = self.opacity.clamp(30, 100);
        self.radius = match self.radius {
            0..=9 => 8,
            10..=13 => 12,
            14..=19 => 16,
            _ => 24,
        };
        self.shadow = self.shadow.min(100);
        self.motion = self.motion.clone().normalized();
        self
    }

    /// 用户改了色 → 变成 custom；只改滑杆（模糊/透明度/圆角/阴影/动效）保持原预设。
    pub fn touched_color(&self, other: &Self) -> bool {
        self.primary != other.primary
            || self.accent != other.accent
            || self.background != other.background
            || self.text != other.text
            || self.text_muted != other.text_muted
    }
}

/// 只认 `#rgb` / `#rrggbb` / `#rrggbbaa` 与 `rgb()/rgba()` 简写。
pub fn valid_color(s: &str) -> bool {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        return matches!(hex.len(), 3 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit());
    }
    let lower = s.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("rgba(")
        .or_else(|| lower.strip_prefix("rgb("))
    {
        let body = rest.trim_end_matches(')');
        let parts: Vec<&str> = body.split(',').map(|p| p.trim()).collect();
        return matches!(parts.len(), 3 | 4)
            && parts.iter().all(|p| {
                p.parse::<f64>()
                    .map(|v| (0.0..=255.0).contains(&v))
                    .unwrap_or(false)
                    || p.ends_with('%')
            });
    }
    false
}

// ───────────────────────── 命令（T-M6-02/03/04/05/06） ─────────────────────────

/// 读当前主题。
#[tauri::command]
pub fn theme_state() -> ThemeConfig {
    crate::app::config::load_global().theme
}

/// 写主题：夹范围 → 改过颜色就标 custom → 落盘 → 广播给所有窗口。
#[tauri::command]
pub fn theme_set(app: tauri::AppHandle, theme: ThemeConfig) -> Result<ThemeConfig, String> {
    apply(&app, theme)
}

/// 切到某套内置主题（动效配置保留用户的）。
#[tauri::command]
pub fn theme_preset(app: tauri::AppHandle, preset: String) -> Result<ThemeConfig, String> {
    let p = Preset::parse(&preset).ok_or_else(|| format!("未知主题：{preset}"))?;
    let mut next = ThemeConfig::from_preset(p);
    next.motion = crate::app::config::load_global().theme.motion;
    apply(&app, next)
}

/// 恢复默认（深色）。
#[tauri::command]
pub fn theme_reset(app: tauri::AppHandle) -> Result<ThemeConfig, String> {
    // 恢复默认色板，但保留用户的动效偏好（无障碍设置不该被「恢复默认」清掉）
    let next = ThemeConfig {
        motion: crate::app::config::load_global().theme.motion,
        ..ThemeConfig::default()
    };
    apply(&app, next)
}

/// 主题换色的唯一入口：设置页、快照应用、首次运行向导都走这里。
pub fn apply(app: &tauri::AppHandle, mut theme: ThemeConfig) -> Result<ThemeConfig, String> {
    if theme.preset != Preset::Custom
        && theme.touched_color(&ThemeConfig::from_preset(theme.preset))
    {
        theme.preset = Preset::Custom;
    }
    theme = theme.normalized();
    if theme.preset == Preset::Custom
        && !theme.touched_color(&ThemeConfig::from_preset(Preset::Dark))
    {
        // 用户只是把颜色调回深色原样，别硬留在 custom
        theme.preset = Preset::Dark;
    }
    let mut cfg = crate::app::config::load_global();
    cfg.theme = theme.clone();
    crate::app::config::save(app, &cfg).map_err(|e| format!("写入配置失败：{e}"))?;
    broadcast(app, &theme);
    Ok(theme)
}

/// 把主题推给所有窗口。前端监听 `theme:change` 后自己 `applyTheme`。
pub fn broadcast(app: &tauri::AppHandle, theme: &ThemeConfig) {
    use tauri::Emitter;
    let _ = app.emit("theme:change", theme.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_presets_are_distinct() {
        let mut seen = std::collections::HashSet::new();
        for p in Preset::ALL {
            let t = ThemeConfig::from_preset(p);
            assert_eq!(t.preset, p);
            assert!(seen.insert(t.background.clone()), "背景色不能重复：{p:?}");
            assert!(valid_color(&t.accent));
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn preset_roundtrips_through_str() {
        for p in Preset::ALL {
            assert_eq!(Preset::parse(p.as_str()), Some(p));
        }
        assert_eq!(Preset::parse("nope"), None);
    }

    #[test]
    fn roundtrip_json_keeps_every_field() {
        let t = ThemeConfig::from_preset(Preset::Glass);
        let json = serde_json::to_string(&t).unwrap();
        let back: ThemeConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, t);
    }

    #[test]
    fn bad_colors_fall_back_to_preset_default() {
        let t = ThemeConfig {
            preset: Preset::Dark,
            accent: "not-a-color".into(),
            text: "#12345".into(),
            ..Default::default()
        }
        .normalized();
        assert_eq!(t.accent, ThemeConfig::from_preset(Preset::Dark).accent);
        assert_eq!(t.text, ThemeConfig::from_preset(Preset::Dark).text);
    }

    #[test]
    fn sliders_are_clamped() {
        let t = ThemeConfig {
            blur: 500,
            opacity: 5,
            radius: 11,
            shadow: 999,
            ..Default::default()
        }
        .normalized();
        assert_eq!(t.blur, 100);
        assert_eq!(t.opacity, 30);
        assert_eq!(t.radius, 12);
        assert_eq!(t.shadow, 100);
    }

    #[test]
    fn reduce_motion_zeroes_transition() {
        let t = ThemeConfig {
            motion: MotionConfig {
                transition: 400,
                island_duration: 900,
                reduce_motion: true,
                ..Default::default()
            },
            ..Default::default()
        }
        .normalized();
        assert_eq!(t.motion.transition, 0);
        assert_eq!(t.motion.island_duration, 80);
    }

    #[test]
    fn color_change_marks_custom() {
        let base = ThemeConfig::from_preset(Preset::Dark);
        let mut edited = base.clone();
        edited.accent = "#ff0000".into();
        assert!(edited.touched_color(&base));
        let mut slide_only = base.clone();
        slide_only.blur = 40;
        assert!(!slide_only.touched_color(&base));
    }

    #[test]
    fn color_validator_accepts_expected_forms() {
        for ok in [
            "#fff",
            "#ffffff",
            "#ffffff80",
            "rgb(1,2,3)",
            "rgba(1,2,3,0.5)",
            "rgb(10%,20%,30%)",
        ] {
            assert!(valid_color(ok), "应当接受：{ok}");
        }
        for bad in [
            "ffffff",
            "#gggggg",
            "#12345",
            "rgb(1,2)",
            "",
            "hsl(1,2%,3%)",
        ] {
            assert!(!valid_color(bad), "应当拒绝：{bad}");
        }
    }
}
