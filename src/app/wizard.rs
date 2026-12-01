//! 首次运行向导（T-M7-07）。
//!
//! 只在 `AppConfig.onboarded == false` 时出现，四步走完写一次配置：
//! 1. 配置位置（展示 + 可打开目录；绿色版的便携标记由打包决定，运行期不改）；
//! 2. 自启方式（三种 + 不自启）；
//! 3. 主题（四套预设）；
//! 4. Dock 位置（底 / 左 / 右）。
//!
//! 后端只负责「收集 + 落盘 + 标记完成」。窗口渲染在前端 `Wizard.tsx`，
//! 设置窗口用 `?page=wizard` 打开同一份前端产物。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct WizardOptions {
    /// off | registry | task | folder
    pub autostart: String,
    /// light | dark | glass | contrast
    pub preset: String,
    /// bottom | left | right
    pub dock_position: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WizardStatus {
    pub needed: bool,
    /// 配置目录绝对路径（界面上直接展示，省得用户去翻 %APPDATA%）
    pub config_dir: String,
    pub exe: String,
    /// 是否便携模式（配置写在 exe 旁边的 `data/`）
    pub portable: bool,
}

pub fn pending(app: &tauri::AppHandle) -> bool {
    !crate::app::config::load(app).onboarded
}

pub fn status(app: &tauri::AppHandle) -> WizardStatus {
    let cfg = crate::app::config::load(app);
    WizardStatus {
        needed: !cfg.onboarded,
        config_dir: crate::app::config::config_dir(app)
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default(),
        exe: crate::platform::current_exe(),
        portable: crate::app::config::portable_dir().is_some(),
    }
}

/// 走完向导：一次性应用所有选择并标记完成。
pub fn finish(app: &tauri::AppHandle, opts: WizardOptions) -> Result<(), String> {
    // 主题先应用（会写一次配置），再补其它字段，避免来回读盘三次
    let preset = crate::app::theme::Preset::parse(&opts.preset)
        .ok_or_else(|| format!("不认识的主题：{}", opts.preset))?;
    crate::app::theme::apply(app, crate::app::theme::ThemeConfig::from_preset(preset))?;

    let mut cfg = crate::app::config::load(app);
    if !matches!(opts.dock_position.as_str(), "bottom" | "left" | "right") {
        return Err(format!("非法的 Dock 位置：{}", opts.dock_position));
    }
    cfg.dock.position = opts.dock_position.clone();
    cfg.onboarded = true;
    crate::app::config::save(app, &cfg).map_err(|e| format!("写入配置失败：{e}"))?;

    // 自启最后设：它会调 schtasks / powershell，可能慢，失败不该让向导卡住
    if !opts.autostart.is_empty() && opts.autostart != "off" {
        let mode = crate::app::autostart::Mode::parse(&opts.autostart)
            .ok_or_else(|| format!("不认识的自启方式：{}", opts.autostart))?;
        if let Err(e) = crate::app::autostart::set(app, mode) {
            tracing::warn!("向导设置自启失败（不影响其它设置）：{e}");
        }
    }

    use tauri::Emitter;
    let _ = app.emit("config:reload", ());
    let _ = app.emit("wizard:done", ());
    Ok(())
}

/// 直接跳过：不改任何设置，只标记「别再问了」。
pub fn skip(app: &tauri::AppHandle) -> Result<(), String> {
    let mut cfg = crate::app::config::load(app);
    cfg.onboarded = true;
    crate::app::config::save(app, &cfg).map_err(|e| format!("写入配置失败：{e}"))?;
    use tauri::Emitter;
    let _ = app.emit("wizard:done", ());
    Ok(())
}

#[tauri::command]
pub fn wizard_status(app: tauri::AppHandle) -> WizardStatus {
    status(&app)
}

#[tauri::command]
pub fn wizard_finish(app: tauri::AppHandle, opts: WizardOptions) -> Result<(), String> {
    finish(&app, opts)
}

#[tauri::command]
pub fn wizard_skip(app: tauri::AppHandle) -> Result<(), String> {
    skip(&app)
}

/// 打开配置目录（向导第一步「我的配置放哪」）。
#[tauri::command]
pub fn wizard_open_config_dir(app: tauri::AppHandle) -> Result<(), String> {
    let dir = crate::app::config::config_dir(&app).map_err(|e| format!("{e}"))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败：{e}"))?;
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(dir)
            .spawn()
            .map_err(|e| format!("打开资源管理器失败：{e}"))?;
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_default_to_empty() {
        let o = WizardOptions::default();
        assert!(o.autostart.is_empty() && o.preset.is_empty() && o.dock_position.is_empty());
    }

    #[test]
    fn options_deserialize_from_camel_case() {
        let o: WizardOptions =
            serde_json::from_str(r#"{"autostart":"task","preset":"glass","dockPosition":"left"}"#)
                .unwrap();
        assert_eq!(o.autostart, "task");
        assert_eq!(o.preset, "glass");
        assert_eq!(o.dock_position, "left");
    }

    #[test]
    fn status_is_serializable() {
        let s = WizardStatus {
            needed: true,
            config_dir: "C:\\x".into(),
            exe: "C:\\x\\desop.exe".into(),
            portable: false,
        };
        let j = serde_json::to_string(&s).unwrap();
        assert!(j.contains("configDir") && j.contains("needed"));
    }
}
