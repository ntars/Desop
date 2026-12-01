//! 主题系统（M6）。T-M6-02..06，规格见手册 §6.13。
//!
//! 三层：
//! 1. **本文件** 的 `ThemeConfig` 是唯一真源，落盘 `<config>/theme.json`（§6.13.3）；
//! 2. **前端** `ui/src/theme/tokens.ts` 把配置展开成 CSS 变量（`--ds-*`）；
//! 3. 部件只引用变量，不写字面量。
//!
//! 为什么主题单独落一个文件而不塞在 `config.json` 里：
//! 用户调色是高频操作（拖滑杆），而 `config.json` 里还有 Dock 项、小组件布局这些
//! 结构复杂、写坏代价高的数据。分开写，拖滑杆时不会连带改布局文件。
//!
//! ## 与旧实现的差别（v3 手册 §6.13.1 / §6.13.2）
//!
//! - 预设**只有两套**：浅色 / 深色。原「毛玻璃」「高对比」降级为参数
//!   （`glassStrength`、`contrastBoost`），不再是与配色互斥的第四、第五套。
//! - 没有 `custom` 预设。是否被改过由 `is_modified()` 现算，
//!   不维护 dirty 标记——与预设默认值比对本就是最可靠的判断（§6.13.3）。
//! - 圆角是 **0–24 连续值**，不是 8/12/16/24 四档。

use serde::{Deserialize, Serialize};

/// 内置主题（§6.13.1：只有两套）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Light,
    #[default]
    Dark,
}

impl Preset {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim() {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => return None,
        })
    }

    pub const ALL: [Preset; 2] = [Self::Light, Self::Dark];
}

/// 动效配置（T-M6-06）。不属于 §6.13.2 的「主题五值」，是 Dock / 灵动岛的动画参数。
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
    /// 是否尊重「减少动态效果」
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
            self.transition = 0;
            self.island_duration = 80;
        }
        self
    }
}

/// 完整主题配置。
///
/// 可调项对齐两处要求：
/// - §6.13.2 的五个核心参数（`accent` / `accent_alt` / `background` /
///   `corner_radius` / `glass_strength`）+ `contrast_boost`；
/// - T-M6-03/04/05 卡面额外点名的文字色、整体透明度、阴影强度。
///
/// 卡面是「唯一执行单元」，所以卡面点名的项不删；§6.13.2 点名的 `accentAlt`
/// 与 `contrastBoost` 补上。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThemeConfig {
    pub preset: Preset,
    /// 主色：高亮、选中态、进度条、按钮
    pub accent: String,
    /// 强调色：通知红点、警告态（§6.13.2 第 2 项）
    pub accent_alt: String,
    /// 面板底色
    pub background: String,
    /// 文字色（T-M6-03）
    pub text: String,
    /// 次要文字色（T-M6-03）
    pub text_muted: String,
    /// 圆角 0–24px（§6.13.2 第 4 项）
    pub corner_radius: u32,
    /// 毛玻璃强度 0–100%（§6.13.2 第 5 项）
    pub glass_strength: u32,
    /// 整体透明度 30–100（T-M6-04）
    pub opacity: u32,
    /// 阴影强度 0–100（T-M6-05）
    pub shadow: u32,
    /// 高对比增强（原「高对比主题」降级而来，§6.13.1）
    pub contrast_boost: bool,
    pub motion: MotionConfig,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self::from_preset(Preset::Dark)
    }
}

impl ThemeConfig {
    /// 两套预设的完整色板。
    pub fn from_preset(p: Preset) -> Self {
        let (
            accent,
            accent_alt,
            background,
            text,
            text_muted,
            corner_radius,
            glass_strength,
            opacity,
            shadow,
        ) = match p {
            // 浅色：白底深字、轻阴影、无默认毛玻璃
            Preset::Light => (
                "#0a84ff", "#ff3b30", "#f5f5f7", "#1c1c1e", "#6b6b70", 12, 0, 100, 18,
            ),
            // 深色：手册 §6.13.3 示例值
            Preset::Dark => (
                "#5b8def", "#f85149", "#1b1e26", "#e6e8ee", "#9aa3b5", 12, 60, 100, 30,
            ),
        };
        Self {
            preset: p,
            accent: accent.into(),
            accent_alt: accent_alt.into(),
            background: background.into(),
            text: text.into(),
            text_muted: text_muted.into(),
            corner_radius,
            glass_strength,
            opacity,
            shadow,
            contrast_boost: false,
            motion: MotionConfig::default(),
        }
    }

    /// 是否与当前预设的默认值有差异（§6.13.3：靠比对，不维护 dirty 标记）。
    pub fn is_modified(&self) -> bool {
        let base = Self::from_preset(self.preset);
        self.accent != base.accent
            || self.accent_alt != base.accent_alt
            || self.background != base.background
            || self.text != base.text
            || self.text_muted != base.text_muted
            || self.corner_radius != base.corner_radius
            || self.glass_strength != base.glass_strength
            || self.opacity != base.opacity
            || self.shadow != base.shadow
            || self.contrast_boost != base.contrast_boost
    }

    /// 夹范围 + 颜色格式校验。非法颜色退回当前预设默认值（§6.13.3：夹紧不静默丢弃，
    /// 具体提示由前端在拿到返回的 `ThemeConfig` 后比对展示）。
    pub fn normalized(mut self) -> Self {
        let fallback = Self::from_preset(self.preset);
        macro_rules! fix {
            ($field:ident) => {
                if !valid_color(&self.$field) {
                    self.$field = fallback.$field.clone();
                }
            };
        }
        fix!(accent);
        fix!(accent_alt);
        fix!(background);
        fix!(text);
        fix!(text_muted);
        self.corner_radius = self.corner_radius.min(24);
        self.glass_strength = self.glass_strength.min(100);
        self.opacity = self.opacity.clamp(30, 100);
        self.shadow = self.shadow.min(100);
        self.motion = self.motion.clone().normalized();
        self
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

// ───────────────────────── 落盘（§6.13.3） ─────────────────────────

/// `<config>/theme.json`。取不到配置目录（极早期调用）时退到当前目录，
/// 后续有 app handle 的调用会写回正确位置。
pub fn path(app: &tauri::AppHandle) -> std::path::PathBuf {
    crate::app::config::config_dir(app)
        .map(|d| d.join("theme.json"))
        .unwrap_or_else(|_| std::path::PathBuf::from("theme.json"))
}

/// 读主题。文件不存在 / 解析失败都回落默认，并保留坏文件做取证。
pub fn load(app: &tauri::AppHandle) -> ThemeConfig {
    let p = path(app);
    let raw = match std::fs::read_to_string(&p) {
        Ok(s) => s,
        Err(_) => return ThemeConfig::default(),
    };
    match serde_json::from_str::<ThemeConfig>(&raw) {
        Ok(t) => t.normalized(),
        Err(e) => {
            eprintln!("theme.json 解析失败（{}），已重置：{e}", p.display());
            let _ = std::fs::copy(&p, p.with_extension("json.corrupt"));
            ThemeConfig::default()
        }
    }
}

/// 原子写：`theme.json.tmp` → rename（R-DES-09）。
pub fn save(app: &tauri::AppHandle, theme: &ThemeConfig) -> std::io::Result<()> {
    let p = path(app);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = p.with_extension("json.tmp");
    let json = serde_json::to_vec_pretty(theme).map_err(std::io::Error::other)?;
    std::fs::write(&tmp, &json)?;
    std::fs::rename(&tmp, &p)
}

// ───────────────────────── 命令（T-M6-02..06） ─────────────────────────

/// 读当前主题。
#[tauri::command]
pub fn theme_state(app: tauri::AppHandle) -> ThemeConfig {
    load(&app)
}

/// 写主题：夹范围 → 落盘 → 广播给所有窗口。
#[tauri::command]
pub fn theme_set(app: tauri::AppHandle, theme: ThemeConfig) -> Result<ThemeConfig, String> {
    apply(&app, theme)
}

/// 切到某套预设，但**保留用户已经改过的项**（§6.13.3：
/// 「preset 切换保留已调的五个值，只重置没被用户改过的项」）。
#[tauri::command]
pub fn theme_preset(app: tauri::AppHandle, preset: String) -> Result<ThemeConfig, String> {
    let p = Preset::parse(&preset).ok_or_else(|| format!("未知主题：{preset}"))?;
    let cur = load(&app);
    let base = ThemeConfig::from_preset(cur.preset);
    let next = ThemeConfig {
        preset: p,
        // 与旧预设默认值不同的项 = 用户改过 → 搬到新预设上
        accent: keep(cur.accent, base.accent, ThemeConfig::from_preset(p).accent),
        accent_alt: keep(
            cur.accent_alt,
            base.accent_alt,
            ThemeConfig::from_preset(p).accent_alt,
        ),
        background: keep(
            cur.background,
            base.background,
            ThemeConfig::from_preset(p).background,
        ),
        text: keep(cur.text, base.text, ThemeConfig::from_preset(p).text),
        text_muted: keep(
            cur.text_muted,
            base.text_muted,
            ThemeConfig::from_preset(p).text_muted,
        ),
        corner_radius: if cur.corner_radius != base.corner_radius {
            cur.corner_radius
        } else {
            ThemeConfig::from_preset(p).corner_radius
        },
        glass_strength: if cur.glass_strength != base.glass_strength {
            cur.glass_strength
        } else {
            ThemeConfig::from_preset(p).glass_strength
        },
        opacity: if cur.opacity != base.opacity {
            cur.opacity
        } else {
            ThemeConfig::from_preset(p).opacity
        },
        shadow: if cur.shadow != base.shadow {
            cur.shadow
        } else {
            ThemeConfig::from_preset(p).shadow
        },
        contrast_boost: cur.contrast_boost,
        motion: cur.motion,
    };
    apply(&app, next)
}

/// 用户改过的就留用户的，否则用新预设的。
fn keep(cur: String, cur_default: String, new_default: String) -> String {
    if cur != cur_default {
        cur
    } else {
        new_default
    }
}

/// 恢复默认（深色），但保留动效偏好。
#[tauri::command]
pub fn theme_reset(app: tauri::AppHandle) -> Result<ThemeConfig, String> {
    let next = ThemeConfig {
        motion: load(&app).motion,
        ..ThemeConfig::default()
    };
    apply(&app, next)
}

/// 主题写入的唯一入口：设置页、快照应用、首启向导都走这里。
pub fn apply(app: &tauri::AppHandle, theme: ThemeConfig) -> Result<ThemeConfig, String> {
    let theme = theme.normalized();
    save(app, &theme).map_err(|e| format!("写入 theme.json 失败：{e}"))?;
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
    fn two_presets_are_distinct() {
        let mut seen = std::collections::HashSet::new();
        for p in Preset::ALL {
            let t = ThemeConfig::from_preset(p);
            assert_eq!(t.preset, p);
            assert!(seen.insert(t.background.clone()), "背景色不能重复：{p:?}");
            assert!(valid_color(&t.accent));
            assert!(valid_color(&t.accent_alt));
            assert!(valid_color(&t.text));
        }
        assert_eq!(seen.len(), 2, "§6.13.1：只有两套预设");
    }

    #[test]
    fn dark_preset_matches_manual_example() {
        let t = ThemeConfig::from_preset(Preset::Dark);
        assert_eq!(t.accent, "#5b8def");
        assert_eq!(t.accent_alt, "#f85149");
        assert_eq!(t.background, "#1b1e26");
        assert_eq!(t.corner_radius, 12);
        assert_eq!(t.glass_strength, 60);
    }

    #[test]
    fn light_preset_has_no_glass_by_default() {
        assert_eq!(ThemeConfig::from_preset(Preset::Light).glass_strength, 0);
    }

    #[test]
    fn preset_roundtrips_through_str() {
        for p in Preset::ALL {
            assert_eq!(Preset::parse(p.as_str()), Some(p));
        }
        assert_eq!(Preset::parse("nope"), None);
        assert_eq!(Preset::parse("glass"), None, "毛玻璃不再是预设");
        assert_eq!(Preset::parse("contrast"), None, "高对比不再是预设");
    }

    #[test]
    fn roundtrip_json_keeps_every_field() {
        let mut t = ThemeConfig::from_preset(Preset::Dark);
        t.accent = "#123456".into();
        t.contrast_boost = true;
        let json = serde_json::to_string(&t).unwrap();
        let back: ThemeConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(back, t);
    }

    #[test]
    fn bad_colors_fall_back_to_preset_default() {
        let t = ThemeConfig {
            preset: Preset::Dark,
            accent: "not-a-color".into(),
            accent_alt: "#12345".into(),
            ..Default::default()
        }
        .normalized();
        assert_eq!(t.accent, ThemeConfig::from_preset(Preset::Dark).accent);
        assert_eq!(
            t.accent_alt,
            ThemeConfig::from_preset(Preset::Dark).accent_alt
        );
    }

    #[test]
    fn sliders_are_clamped_to_manual_ranges() {
        let t = ThemeConfig {
            corner_radius: 99,
            glass_strength: 500,
            opacity: 5,
            shadow: 999,
            ..Default::default()
        }
        .normalized();
        assert_eq!(t.corner_radius, 24, "§6.13.2：圆角 0–24");
        assert_eq!(t.glass_strength, 100);
        assert_eq!(t.opacity, 30);
        assert_eq!(t.shadow, 100);
    }

    #[test]
    fn radius_is_continuous_not_bucketed() {
        let t = ThemeConfig {
            corner_radius: 7,
            ..Default::default()
        }
        .normalized();
        assert_eq!(t.corner_radius, 7, "连续值不应被吸到 8");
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
    fn modification_detection_covers_every_field() {
        let base = ThemeConfig::from_preset(Preset::Dark);
        assert!(!base.is_modified());

        let mut t = base.clone();
        t.contrast_boost = true;
        assert!(t.is_modified());

        let mut t = base.clone();
        t.corner_radius = 13;
        assert!(t.is_modified());

        let mut t = base.clone();
        t.motion.scale_factor = 2.0;
        assert!(!t.is_modified(), "动效不属于主题是否被改过的判据");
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
