//! 全屏检测（T-M1-06）。
//!
//! 双路：**事件**（`SetWinEventHook` 监听前台切换）+ **矩形比对**（窗口矩形是否盖满所在显示器）。
//! 事件只负责「有变化了，去看一眼」，判定始终由矩形比对给出，避免误判。
//!
//! 注意：桌面本身的窗口（Progman / WorkerW / Shell_TrayWnd）矩形天然铺满，
//! 必须显式排除，否则任务栏隐藏时会把自己判成全屏而暂停壁纸渲染。

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::Mutex;

use anyhow::{bail, Result};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetClassNameW, GetMessageW, GetWindowRect, IsIconic, IsWindowVisible,
    TranslateMessage, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, MSG,
    WINEVENT_OUTOFCONTEXT,
};

use crate::platform::fullscreen_geom::rect_covers;
use crate::platform::{FullscreenCallback, WindowHandle};

static CALLBACKS: Mutex<Vec<FullscreenCallback>> = Mutex::new(Vec::new());
static HOOK_STARTED: AtomicBool = AtomicBool::new(false);
/// 我们自己的壁纸窗口，判定时排除。
static SELF_HWND: AtomicIsize = AtomicIsize::new(0);

/// 登记自身窗口，避免把壁纸层误判成全屏。
pub fn set_self_window(hwnd: WindowHandle) {
    SELF_HWND.store(hwnd.0, Ordering::SeqCst);
}

fn is_shell_window(hwnd: HWND) -> bool {
    let mut buf = [0u16; 256];
    // SAFETY: buf 是有效的可变切片，长度足够。
    let n = unsafe { GetClassNameW(hwnd, &mut buf) };
    if n <= 0 {
        return false;
    }
    let class = String::from_utf16_lossy(&buf[..n as usize]);
    matches!(
        class.as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Button"
    )
}

/// 矩形比对：窗口覆盖其所在显示器的工作区外框，且可见、未最小化。
pub fn is_fullscreen(hwnd: WindowHandle) -> Result<bool> {
    let hw = HWND(hwnd.0 as *mut _);
    if hwnd.0 == 0 || hwnd.0 == SELF_HWND.load(Ordering::SeqCst) {
        return Ok(false);
    }
    if is_shell_window(hw) {
        return Ok(false);
    }
    // SAFETY: 均为只读查询。
    unsafe {
        if !IsWindowVisible(hw).as_bool() || IsIconic(hw).as_bool() {
            return Ok(false);
        }
        let mut rect = RECT::default();
        GetWindowRect(hw, &mut rect)?;

        let mon = MonitorFromWindow(hw, MONITOR_DEFAULTTONEAREST);
        if mon.is_invalid() {
            bail!("MonitorFromWindow 失败");
        }
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            bail!("GetMonitorInfoW 失败");
        }
        let m = info.rcMonitor;
        // 允许 2px 容差：无边框全屏窗口偶尔差 1px
        Ok(rect_covers(
            (rect.left, rect.top, rect.right, rect.bottom),
            (m.left, m.top, m.right, m.bottom),
        ))
    }
}

unsafe extern "system" fn on_win_event(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _idobject: i32,
    _idchild: i32,
    _thread: u32,
    _time: u32,
) {
    if event != EVENT_SYSTEM_FOREGROUND && event != EVENT_SYSTEM_MINIMIZEEND {
        return;
    }
    if hwnd.is_invalid() {
        return;
    }
    let full = is_fullscreen(WindowHandle(hwnd.0 as isize)).unwrap_or(false);
    // 回调必须轻量，避免长时间持锁（手册 §3.3：不许 >100ms 同步操作）。
    if let Ok(list) = CALLBACKS.lock() {
        for cb in list.iter() {
            cb(full);
        }
    }
}

fn start_hook_thread_once() {
    if HOOK_STARTED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }
    std::thread::spawn(|| {
        // SAFETY: 注册进程级 OUTOFCONTEXT 钩子；范围取前台切换~最小化结束。
        unsafe {
            let hook: HWINEVENTHOOK = SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_MINIMIZEEND,
                None,
                Some(on_win_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            );
            if hook.is_invalid() {
                tracing::warn!("SetWinEventHook 失败，全屏检测降级为轮询");
                HOOK_STARTED.store(false, Ordering::SeqCst);
                return;
            }
            tracing::info!("全屏检测钩子已安装");
            let mut msg = MSG::default();
            // OUTOFCONTEXT 事件在注册线程的消息循环上派发，必须跑循环。
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = UnhookWinEvent(hook);
        }
    });
}

/// 订阅全屏状态变化。回调运行在钩子线程，禁止做重活。
pub fn subscribe(cb: FullscreenCallback) -> Result<()> {
    {
        let mut list = CALLBACKS
            .lock()
            .map_err(|_| anyhow::anyhow!("全屏回调表锁中毒"))?;
        list.push(cb);
    }
    start_hook_thread_once();
    Ok(())
}
