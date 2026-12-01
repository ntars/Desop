//! 窗口拖动结束后的吸附（T-M4-12）。
//!
//! 监听 `EVENT_SYSTEM_MOVESIZEEND`（用户松开鼠标那一刻），用**光标位置**判断意图：
//! 用窗口矩形判断会被「窗口本来就在屏幕边」骗到，光标位置才是用户真正指向的地方。

use anyhow::Result;
use windows::Win32::Foundation::{HWND, LPARAM, POINT};
use windows::Win32::Graphics::Gdi::{MonitorFromPoint, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    GetCursorPos, GetWindowThreadProcessId, IsWindowVisible, EVENT_SYSTEM_MOVESIZEEND,
    WINEVENT_OUTOFCONTEXT,
};

use crate::platform::snap_geom::{self, Rect};
use crate::platform::win32::window_mgmt;
use crate::platform::{SnapZone, WindowHandle};

/// 边缘吸附的触发距离（物理像素）。
pub const EDGE: i32 = 8;

fn cursor_work_area() -> Option<Rect> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO};
    // SAFETY: 只读几何。
    unsafe {
        let mut p = POINT::default();
        if GetCursorPos(&mut p).is_err() {
            return None;
        }
        let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            return None;
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = info.rcWork;
        Some(Rect::new(left, top, right - left, bottom - top))
    }
}

/// 光标当前所在的吸附区（供测试与手动吸附用）。
pub fn cursor_zone(edge: i32) -> Result<Option<SnapZone>> {
    // SAFETY: POINT 是 POD。
    let mut p = POINT::default();
    unsafe {
        GetCursorPos(&mut p)?;
    }
    let Some(work) = cursor_work_area() else {
        return Ok(None);
    };
    Ok(snap_geom::zone_for_cursor(p.x, p.y, work, edge.max(EDGE)))
}

/// 判断这个窗口值不值得吸附：跳过 Desop 自己、跳过不可见与无标题窗口。
fn should_snap(hwnd: HWND) -> bool {
    let mut pid = 0u32;
    // SAFETY: 只读属性。
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let mut len = 0;
        len += windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(hwnd);
        if len == 0 {
            return false;
        }
    }
    pid != std::process::id() && pid != 0
}

static ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

unsafe extern "system" fn on_movesizeend(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    if event != EVENT_SYSTEM_MOVESIZEEND || hwnd.is_invalid() || !should_snap(hwnd) {
        return;
    }
    // 回调里做窗口操作可能重入（SetWindowPos 又触发事件），用 ACTIVE 做闸门。
    if ACTIVE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    if let Ok(Some(zone)) = cursor_zone(EDGE) {
        if let Err(e) = window_mgmt::snap_zone(WindowHandle(hwnd.0 as isize), zone) {
            tracing::debug!(error = %e, "吸附失败");
        }
    }
    ACTIVE.store(false, std::sync::atomic::Ordering::SeqCst);
}

/// 订阅拖动结束事件。进程内只需一次。
pub fn subscribe() -> Result<()> {
    // SAFETY: 钩子回调是 extern "system"，生命周期覆盖进程；不挂钩则直接返回错误。
    unsafe {
        let hook = SetWinEventHook(
            EVENT_SYSTEM_MOVESIZEEND,
            EVENT_SYSTEM_MOVESIZEEND,
            None,
            Some(on_movesizeend),
            0,
            0,
            WINEVENT_OUTOFCONTEXT,
        );
        if hook.is_invalid() {
            anyhow::bail!("SetWinEventHook(MOVESIZEEND) 失败");
        }
        // 故意不 UnhookWinEvent：钩子必须活到进程退出，泄漏是设计。
        let _ = UnhookWinEvent;
    }
    tracing::info!("窗口吸附已启用");
    Ok(())
}

#[allow(dead_code)]
fn _keep_lparam(_: LPARAM) {}
