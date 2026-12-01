//! 隐藏 / 恢复 Windows 原生任务栏（T-M3-06、T-M3-07）。
//!
//! 手册 4.4 的实现要点：`FindWindowW("Shell_TrayWnd")` + `ShowWindow(SW_HIDE)`。
//! 三个坑都在这里处理：
//! 1. 隐藏后开始菜单可能打不开 → 不阻塞，由 Dock 的「开始」入口兜底（`shell:AppsFolder`）；
//! 2. Explorer 重启后任务栏回来 → [`spawn_watchdog`] 轮询重新隐藏；
//! 3. 精简版/魔改版找不到 Shell_TrayWnd → 返回错误由调用方降级为 WARN，不能阻塞启动。

use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{bail, Result};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, FindWindowW, GetForegroundWindow, IsWindowVisible, ShowWindow, SW_HIDE, SW_SHOW,
};

/// 看门狗是否继续工作；用户关掉「隐藏任务栏」后置 false 让线程自然退出。
static WATCHDOG_ACTIVE: AtomicBool = AtomicBool::new(false);

/// 主任务栏窗口。
fn primary() -> Option<HWND> {
    // SAFETY: 纯查询；0.62 的 FindWindowW 返回 Result（找不到即 Err）。
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }
        .ok()
        .filter(|h| !h.0.is_null())
}

/// 副屏任务栏（Windows 10/11 多屏时每屏一个）。
fn secondary() -> Vec<HWND> {
    let mut out = Vec::new();
    let mut after = HWND::default();
    loop {
        // SAFETY: FindWindowExW 是纯查询，返回值立即判空；`after` 始终来自上一次的合法返回值。
        let h = unsafe {
            FindWindowExW(
                None,
                Some(after),
                w!("Shell_SecondaryTrayWnd"),
                PCWSTR::null(),
            )
        };
        match h {
            Ok(h) if !h.0.is_null() => {
                out.push(h);
                after = h;
            }
            _ => break,
        }
    }
    out
}

fn all() -> Vec<HWND> {
    let mut v: Vec<HWND> = primary().into_iter().collect();
    v.extend(secondary());
    v
}

pub fn hide() -> Result<()> {
    let bars = all();
    if bars.is_empty() {
        bail!("找不到任务栏（Shell_TrayWnd）");
    }
    for h in &bars {
        // SAFETY: 句柄来自 FindWindow*，ShowWindow 只改变可见性。
        unsafe {
            let _ = ShowWindow(*h, SW_HIDE);
        }
    }
    Ok(())
}

pub fn show() -> Result<()> {
    let bars = all();
    if bars.is_empty() {
        bail!("找不到任务栏（Shell_TrayWnd）");
    }
    for h in &bars {
        // SAFETY: 同上，仅切换可见性。
        unsafe {
            let _ = ShowWindow(*h, SW_SHOW);
        }
    }
    Ok(())
}

pub fn is_hidden() -> Result<bool> {
    match primary() {
        // SAFETY: 纯查询。
        Some(h) => Ok(!unsafe { IsWindowVisible(h) }.as_bool()),
        None => Ok(false),
    }
}

/// T-M3-07：Explorer 重启会把任务栏带回来。
///
/// 手册原文要求监听 `TaskbarCreated` 广播；这里沿用 M1 的做法用轮询——
/// 广播消息要求自建隐藏窗口并注册类，收益只是到达更快（<1s），
/// 而轮询同样覆盖「Explorer 重启」与「被其它工具改回」两种情形。
pub fn spawn_watchdog(interval_ms: u64) {
    WATCHDOG_ACTIVE.store(true, Ordering::SeqCst);
    std::thread::spawn(move || {
        while WATCHDOG_ACTIVE.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(interval_ms));
            if !WATCHDOG_ACTIVE.load(Ordering::SeqCst) {
                break;
            }
            tick();
        }
    });
}

/// 停止看门狗（用户关掉「隐藏任务栏」时调用），下一轮循环退出。
pub fn stop_watchdog() {
    WATCHDOG_ACTIVE.store(false, Ordering::SeqCst);
}

/// 看门狗单轮：按「当前是否全屏」决定任务栏该不该隐藏。
///
/// 手册 T-M3-07 要求「Explorer 重启后重新隐藏；全屏应用时临时恢复」，
/// 两件事合成一个判据——目标状态 = !全屏。这样不需要分别处理
/// 「被 Explorer 带回来」和「全屏退出后要收回去」，也不会两者互相打架。
fn tick() {
    if primary().is_none() {
        return;
    }
    // SAFETY: GetForegroundWindow 是纯查询，拿不到窗口返回空句柄，下面判空。
    let fg = unsafe { GetForegroundWindow() };
    let fullscreen = if fg.0.is_null() {
        false
    } else {
        crate::platform::win32::fullscreen::is_fullscreen(crate::platform::WindowHandle(
            fg.0 as isize,
        ))
        .unwrap_or(false)
    };
    let want_hidden = crate::platform::fullscreen_geom::taskbar_should_hide(fullscreen);
    match is_hidden() {
        Ok(hidden) if hidden != want_hidden => {
            let r = if want_hidden { hide() } else { show() };
            match r {
                Ok(()) => tracing::info!(want_hidden, "任务栏状态已按看门狗修正"),
                Err(e) => tracing::warn!(error = %e, want_hidden, "修正任务栏状态失败"),
            }
        }
        Ok(_) => {}
        Err(e) => tracing::debug!(error = %e, "查询任务栏状态失败"),
    }
}

/// T-M3-07 的轮询间隔：太快占 CPU，太慢会让用户看到任务栏闪一下。
pub const WATCHDOG_INTERVAL_MS: u64 = 1000;
