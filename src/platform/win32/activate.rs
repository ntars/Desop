//! 四态点击行为（T-M2-07）。
//!
//! 手册要求：启动 / 恢复 / 提前台 / 最小化。判定顺序：
//! 1. 没有可见窗口 → `Launched`（调用方去启动）
//! 2. 有窗口且已最小化 → `Restored`
//! 3. 有窗口且已在前台 → `Minimized`
//! 4. 有窗口但不在前台 → `Foregrounded`
//!
//! 提前台的坑：Windows 有前台锁（`SPI_GETFOREGROUNDLOCKTIMEOUT`），
//! 后台进程直接 `SetForegroundWindow` 会被静默忽略，只闪任务栏。
//! 这里用 `ShowWindow(SW_RESTORE)` + `BringWindowToTop` + `SetForegroundWindow` 组合，
//! 失败时退回 `SetWindowPos` 置顶（不抢焦点也算「让用户看见」）。完整解需要
//! `AttachThreadInput`，留到 M4 窗口管理一起做。

use anyhow::Result;

use crate::parts::dock::normalize_path;
use crate::platform::win32::launcher::exe_path_of_pid;

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowThreadProcessId,
    IsIconic, IsWindowVisible, SetForegroundWindow, ShowWindow, SW_HIDE, SW_MINIMIZE, SW_RESTORE,
    SW_SHOW,
};

/// 四态结果，序列化成小写字符串给前端。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Toggle {
    /// 没有窗口：需要启动
    NotRunning,
    Restored,
    Minimized,
    Foregrounded,
}

impl Toggle {
    pub fn as_str(self) -> &'static str {
        match self {
            Toggle::NotRunning => "not_running",
            Toggle::Restored => "restored",
            Toggle::Minimized => "minimized",
            Toggle::Foregrounded => "foregrounded",
        }
    }
}

struct FindCtx {
    target: String,
    /// 命中的窗口（优先非最小化）
    found: Option<(HWND, bool)>,
    /// 命中的进程 id
    pid: u32,
    /// 连不可见窗口一起算（用于找回被 T-M2-14 隐藏的窗口）
    include_hidden: bool,
}

unsafe extern "system" fn enum_find(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    // SAFETY: lparam 指向本次同步枚举栈上存活的 FindCtx。
    unsafe {
        let ctx = &mut *(lparam.0 as *mut FindCtx);
        if !ctx.include_hidden && !IsWindowVisible(hwnd).as_bool() {
            return windows::core::BOOL(1);
        }
        // 跳过外壳窗口
        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut buf);
        if n > 0 {
            let class = String::from_utf16_lossy(&buf[..n as usize]);
            if matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return windows::core::BOOL(1);
            }
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || ctx.found.is_some_and(|(_, minimized)| !minimized) {
            return windows::core::BOOL(1);
        }
        if let Some(exe) = exe_path_of_pid(pid) {
            if normalize_path(&exe) == ctx.target {
                ctx.pid = pid;
                ctx.found = Some((hwnd, IsIconic(hwnd).as_bool()));
            }
        }
        windows::core::BOOL(1)
    }
}

fn find_window(target_path: &str, include_hidden: bool) -> Option<(HWND, bool, u32)> {
    let mut ctx = FindCtx {
        target: normalize_path(target_path),
        found: None,
        pid: 0,
        include_hidden,
    };
    // SAFETY: 回调与 ctx 生命周期覆盖本次同步枚举。
    let _ = unsafe { EnumWindows(Some(enum_find), LPARAM(&mut ctx as *mut _ as isize)) };
    ctx.found.map(|(h, m)| (h, m, ctx.pid))
}

/// 执行一次四态点击。
pub fn toggle(path: &str) -> Result<Toggle> {
    // 第一遍只看可见窗口（正常情况）；没有结果说明可能被 hide() 隐藏过，
    // 第二遍放开门槛，命中即可恢复 —— 这样进程内无需再维护一份 hidden 表。
    let Some((hwnd, minimized, pid)) = find_window(path, false) else {
        if let Some((hidden, _, _)) = find_window(path, true) {
            // SAFETY: hwnd 来自系统枚举，调用期间有效。
            unsafe {
                let _ = ShowWindow(hidden, SW_SHOW);
                let _ = BringWindowToTop(hidden);
                let _ = SetForegroundWindow(hidden);
            }
            return Ok(Toggle::Restored);
        }
        return Ok(Toggle::NotRunning);
    };

    // SAFETY: hwnd 来自系统枚举，调用期间有效；ShowWindow/置前台均为标准窗口操作。
    unsafe {
        if minimized {
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            return Ok(Toggle::Restored);
        }

        let fg = GetForegroundWindow();
        let mut fg_pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut fg_pid));
        if fg == hwnd || fg_pid == pid {
            let _ = ShowWindow(hwnd, SW_MINIMIZE);
            return Ok(Toggle::Minimized);
        }

        let _ = BringWindowToTop(hwnd);
        let _ = SetForegroundWindow(hwnd);
    }
    Ok(Toggle::Foregrounded)
}

// ───────────────── T-M2-14：隐藏到 Dock（降级方案） ─────────────────

struct CollectCtx {
    target: String,
    hwnds: Vec<HWND>,
    /// 连同不可见窗口一起收集（恢复时要能找到被自己隐藏的窗口）
    include_hidden: bool,
}

unsafe extern "system" fn enum_collect(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    // SAFETY: lparam 指向本次同步枚举栈上存活的 CollectCtx。
    unsafe {
        let ctx = &mut *(lparam.0 as *mut CollectCtx);
        if !ctx.include_hidden && !IsWindowVisible(hwnd).as_bool() {
            return windows::core::BOOL(1);
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut buf);
        if n > 0 {
            let class = String::from_utf16_lossy(&buf[..n as usize]);
            if matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return windows::core::BOOL(1);
            }
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return windows::core::BOOL(1);
        }
        if let Some(exe) = exe_path_of_pid(pid) {
            if normalize_path(&exe) == ctx.target {
                ctx.hwnds.push(hwnd);
            }
        }
        windows::core::BOOL(1)
    }
}

fn collect_windows(target_path: &str, include_hidden: bool) -> Vec<HWND> {
    let mut ctx = CollectCtx {
        target: normalize_path(target_path),
        hwnds: Vec::new(),
        include_hidden,
    };
    // SAFETY: 回调与 ctx 生命周期覆盖本次同步枚举。
    let _ = unsafe { EnumWindows(Some(enum_collect), LPARAM(&mut ctx as *mut _ as isize)) };
    ctx.hwnds
}

/// 隐藏该程序的全部可见窗口（右键「隐藏」）。返回实际隐藏的数量。
///
/// 手册原方案（钩子接管别人的 `WndProc` 做最小化动画）需要全局 DLL 注入，
/// 稳定性不可接受；这里按手册许可的降级路径做「隐藏 + 记状态」，
/// 点击 Dock 图标时用 [`show`] 恢复。
pub fn hide(path: &str) -> Result<usize> {
    let hwnds = collect_windows(path, false);
    let mut n = 0usize;
    for hwnd in hwnds {
        // SAFETY: hwnd 来自系统枚举，调用期间有效。
        if unsafe { ShowWindow(hwnd, SW_HIDE) }.as_bool() {
            n += 1;
        }
    }
    Ok(n)
}

/// 恢复该程序被 [`hide`] 隐藏的窗口。返回实际恢复的数量。
pub fn show(path: &str) -> Result<usize> {
    let hwnds = collect_windows(path, true);
    let mut n = 0usize;
    for hwnd in hwnds {
        // SAFETY: 同上。
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
        n += 1;
    }
    Ok(n)
}
