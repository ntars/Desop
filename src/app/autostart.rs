//! 自启配置与命令（T-M7-03）。
//!
//! 配置里只记「用户选了哪种」，实际是否生效以注册表/任务/快捷方式的真实状态为准——
//! 用户可能在任务管理器里手动关掉，这时设置页要能看出来并提示「已失效，点此重装」。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// 不自启（默认）
    #[default]
    Off,
    /// `HKCU\...\Run`
    Registry,
    /// 任务计划 ONLOGON
    Task,
    /// 启动文件夹快捷方式
    Folder,
}

impl Mode {
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Off => "off",
            Mode::Registry => "registry",
            Mode::Task => "task",
            Mode::Folder => "folder",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Mode::Off),
            "registry" => Some(Mode::Registry),
            "task" => Some(Mode::Task),
            "folder" => Some(Mode::Folder),
            _ => None,
        }
    }

    pub const ALL: [Mode; 4] = [Mode::Off, Mode::Registry, Mode::Task, Mode::Folder];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AutoStartConfig {
    pub mode: Mode,
}

impl Default for AutoStartConfig {
    fn default() -> Self {
        Self { mode: Mode::Off }
    }
}

/// 给前端的状态：配置值 + 真实生效项 + 当前 exe。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AutoStartState {
    pub mode: Mode,
    /// 真实生效的项，可能比 `mode` 多（历史遗留）或少（被手动关掉）
    pub active: Vec<String>,
    pub exe: String,
    /// 配置与真实状态不一致时为 true，界面提示「点此修复」
    pub stale: bool,
}

pub fn state(app: &tauri::AppHandle) -> AutoStartState {
    let mode = crate::app::config::load(app).autostart.mode;
    let active = crate::platform::autostart_state();
    let want = mode.as_str();
    let stale = if mode == Mode::Off {
        !active.is_empty()
    } else {
        active.len() != 1 || active[0] != want
    };
    AutoStartState {
        mode,
        active,
        exe: crate::platform::current_exe(),
        stale,
    }
}

pub fn set(app: &tauri::AppHandle, mode: Mode) -> Result<AutoStartState, String> {
    let exe = crate::platform::current_exe();
    if exe.is_empty() && mode != Mode::Off {
        return Err("拿不到当前 exe 路径，无法设置自启".into());
    }
    crate::platform::autostart_apply(mode.as_str(), &exe).map_err(|e| format!("{e:#}"))?;
    let mut cfg = crate::app::config::load(app);
    cfg.autostart.mode = mode;
    crate::app::config::save(app, &cfg).map_err(|e| format!("写配置失败：{e}"))?;
    Ok(state(app))
}

#[tauri::command]
pub fn autostart_get(app: tauri::AppHandle) -> AutoStartState {
    state(&app)
}

#[tauri::command]
pub fn autostart_set(app: tauri::AppHandle, mode: String) -> Result<AutoStartState, String> {
    let m = Mode::parse(&mode).ok_or_else(|| format!("不认识的模式：{mode}"))?;
    set(&app, m)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_roundtrip_through_str() {
        for m in Mode::ALL {
            assert_eq!(Mode::parse(m.as_str()), Some(m));
        }
        assert_eq!(Mode::parse("automatic"), None);
    }

    #[test]
    fn default_is_off() {
        assert_eq!(AutoStartConfig::default().mode, Mode::Off);
        assert_eq!(Mode::default(), Mode::Off);
    }

    #[test]
    fn config_serializes_as_lowercase_string() {
        let c = AutoStartConfig { mode: Mode::Folder };
        assert_eq!(serde_json::to_string(&c).unwrap(), r#"{"mode":"folder"}"#);
    }
}
