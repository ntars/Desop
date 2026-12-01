//! 守护自恢复的主程序侧（T-M7-04）。
//!
//! 手里只有三件事：
//! 1. 找到同目录的 `desop-watchdog.exe`（绿色版/安装包都放一起）；
//! 2. 启动它并把自己 pid 告诉它；
//! 3. 正常退出前写「再见标记」，让 watchdog 别把自己拉回来。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GuardConfig {
    /// 默认开：桌面外壳崩了没人管，用户就只剩一个没有 Dock 的桌面
    pub enabled: bool,
}

impl Default for GuardConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuardState {
    pub enabled: bool,
    /// 守护程序路径（找不到时为 None，界面提示「安装包不完整」）
    pub path: Option<String>,
    /// 守护进程是否在跑
    pub running: bool,
    /// 守护进程 pid
    pub pid: Option<u32>,
}

fn exe_suffix() -> &'static str {
    if cfg!(windows) {
        ".exe"
    } else {
        ""
    }
}

/// watchdog 放在主 exe 同一个目录里。
pub fn watchdog_path() -> Option<std::path::PathBuf> {
    let cur = std::env::current_exe().ok()?;
    let dir = cur.parent()?.to_path_buf();
    let p = dir.join(format!("desop-watchdog{}", exe_suffix()));
    if p.is_file() {
        return Some(p);
    }
    // 开发期：`target/debug/desop` 旁边就是 `target/debug/desop-watchdog`
    None
}

fn lock_pid() -> Option<u32> {
    let lock = crate::daemon::watchdog::lock_path();
    let s = std::fs::read_to_string(lock).ok()?;
    let pid: u32 = s.trim().parse().ok()?;
    if crate::daemon::watchdog::pid_alive(pid) {
        Some(pid)
    } else {
        None
    }
}

pub fn state(app: &tauri::AppHandle) -> GuardState {
    let enabled = crate::app::config::load(app).guard.enabled;
    let path = watchdog_path();
    let pid = lock_pid();
    GuardState {
        enabled,
        path: path.map(|p| p.to_string_lossy().to_string()),
        running: pid.is_some(),
        pid,
    }
}

/// 启动守护。已在跑就返回现有 pid（幂等）。
pub fn start(_app: &tauri::AppHandle) -> Result<GuardState, String> {
    if let Some(pid) = lock_pid() {
        return Ok(GuardState {
            enabled: true,
            path: watchdog_path().map(|p| p.to_string_lossy().to_string()),
            running: true,
            pid: Some(pid),
        });
    }
    let exe = watchdog_path().ok_or_else(|| {
        "找不到 desop-watchdog.exe（应和主程序在同一目录，请重新安装或解压完整压缩包）".to_string()
    })?;
    let main = crate::platform::current_exe();
    if main.is_empty() {
        return Err("拿不到主程序路径".into());
    }
    let mut cmd = std::process::Command::new(&exe);
    cmd.args(["--watch", &std::process::id().to_string(), "--exe", &main]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // DETACHED_PROCESS：守护不能跟着主进程的控制台一起收掉
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS);
    }
    let child = cmd.spawn().map_err(|e| format!("启动守护失败：{e}"))?;
    tracing::info!("守护已启动，pid {}", child.id());
    Ok(GuardState {
        enabled: true,
        path: Some(exe.to_string_lossy().to_string()),
        running: true,
        pid: Some(child.id()),
    })
}

/// 正常退出前调用：写「再见标记」，守护看到就不再拉起。
pub fn farewell() {
    let p = crate::daemon::watchdog::bye_path(std::process::id());
    if let Err(e) = std::fs::write(&p, b"bye") {
        tracing::warn!("写退出标记失败（守护可能把进程再拉起来）：{e}");
    }
}

#[tauri::command]
pub fn guard_state(app: tauri::AppHandle) -> GuardState {
    state(&app)
}

#[tauri::command]
pub fn guard_set(app: tauri::AppHandle, enabled: bool) -> Result<GuardState, String> {
    let mut cfg = crate::app::config::load(&app);
    cfg.guard.enabled = enabled;
    crate::app::config::save(&app, &cfg).map_err(|e| format!("写配置失败：{e}"))?;
    if enabled {
        start(&app)
    } else {
        // 关掉时不杀守护（杀掉它反而无法保护「下次启动」），下次启动不再拉起
        Ok(state(&app))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_is_on_by_default() {
        assert!(GuardConfig::default().enabled);
    }

    #[test]
    fn suffix_matches_platform() {
        assert_eq!(exe_suffix(), if cfg!(windows) { ".exe" } else { "" });
    }
}
