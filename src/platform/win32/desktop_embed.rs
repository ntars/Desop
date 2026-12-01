//! 桌面层嵌入（T-M1-03 嵌入 / T-M1-04 鲁棒性 / T-M1-05 不抢焦点）。
//!
//! 算法（手册 §2.3）：
//! 1. `FindWindowW("Progman")`
//! 2. 发未文档化消息 `0x052C`（两种参数格式都试），让 Progman 生成 WorkerW
//! 3. `EnumWindows` 找带 `SHELLDLL_DefView` 子窗口的顶层窗口
//! 4. 取它的**兄弟** WorkerW（带 DefView 的那个之上是图标层，兄弟才是壁纸层）
//! 5. `SetParent` 到该 WorkerW，并按虚拟屏尺寸铺满
//!
//! 已知坑（手册 §2.3 / T-M1-03 调试路径）：
//! - `0x052C` 未文档化，高版本可能失效 → 降级为「普通置底窗口」
//! - 多显示器：WorkerW 覆盖整个虚拟桌面，用 `SM_*VIRTUALSCREEN` 一次性铺满
//! - Explorer 重启后 WorkerW 消失 → 2s 轮询 `IsWindow` 并重嵌
//!   （`TaskbarCreated` 消息更快，但需要隐藏窗口接收广播；轮询更省事且够可靠）

use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::Duration;

use anyhow::{bail, Result};
use windows::core::{w, BOOL, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetParent, GetSystemMetrics,
    GetWindowLongPtrW, IsWindow, SendMessageTimeoutW, SetParent, SetWindowLongPtrW, SetWindowPos,
    GWL_EXSTYLE, SMTO_NORMAL, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
    SM_YVIRTUALSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_SHOWWINDOW, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW,
};

use crate::platform::WindowHandle;

/// 未文档化消息：让 Progman 在其下生成承载壁纸的 WorkerW。
const WM_SPAWN_WORKER: u32 = 0x052C;

/// 已嵌入的壁纸窗口句柄（0 = 未登记）。
static WALLPAPER_HWND: AtomicIsize = AtomicIsize::new(0);

struct EnumCtx {
    defview_parent: Option<HWND>,
}

unsafe extern "system" fn enum_find_defview(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam 由 find_host 传入，指向该调用栈上存活的 EnumCtx。
    let ctx = unsafe { &mut *(lparam.0 as *mut EnumCtx) };
    // SAFETY: 只读查询，参数均为合法的类名/空窗口名。
    let found = unsafe { FindWindowExW(Some(hwnd), None, w!("SHELLDLL_DefView"), PCWSTR::null()) };
    if let Ok(defview) = found {
        if !defview.is_invalid() {
            ctx.defview_parent = Some(hwnd);
            return BOOL(0); // 找到即停止枚举
        }
    }
    BOOL(1)
}

fn trigger_workerw(progman: HWND) {
    // SAFETY: progman 来自 FindWindowW，已判有效；超时 1s 避免卡死。
    unsafe {
        let _ = SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKER,
            WPARAM(0),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            None,
        );
        // 部分 Windows 版本要求 wParam = 0xD 才会生成 WorkerW
        let _ = SendMessageTimeoutW(
            progman,
            WM_SPAWN_WORKER,
            WPARAM(0xD),
            LPARAM(0),
            SMTO_NORMAL,
            1000,
            None,
        );
    }
}

/// 找到承载壁纸的宿主窗口（WorkerW 的兄弟；失败则退回 Progman/DefView 父窗口）。
pub fn find_host() -> Result<HWND> {
    // SAFETY: 纯查询调用。
    let progman = unsafe { FindWindowW(w!("Progman"), PCWSTR::null()) }
        .ok()
        .filter(|h| !h.is_invalid());

    if let Some(p) = progman {
        trigger_workerw(p);
    }

    let mut ctx = EnumCtx {
        defview_parent: None,
    };
    // SAFETY: 回调与 ctx 生命周期覆盖本次同步枚举。
    unsafe {
        EnumWindows(Some(enum_find_defview), LPARAM(&mut ctx as *mut _ as isize))?;
    }

    let parent = match ctx.defview_parent.or(progman) {
        Some(p) => p,
        None => bail!("找不到 Progman / SHELLDLL_DefView，可能不是标准 Windows 桌面"),
    };

    // 关键：取「带 DefView 的窗口」的兄弟 WorkerW，否则会盖住桌面图标。
    // SAFETY: 只读枚举。
    if let Ok(sibling) = unsafe { FindWindowExW(None, Some(parent), w!("WorkerW"), PCWSTR::null()) }
    {
        if !sibling.is_invalid() {
            return Ok(sibling);
        }
    }
    Ok(parent)
}

/// T-M1-05：不抢焦点、不进 Alt-Tab。
fn apply_no_activate_styles(hwnd: HWND) -> Result<()> {
    // SAFETY: 读改写扩展样式，句柄有效。
    unsafe {
        let ex = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new = ex | (WS_EX_NOACTIVATE.0 as isize) | (WS_EX_TOOLWINDOW.0 as isize);
        if new != ex {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new);
        }
    }
    Ok(())
}

/// 铺满整个虚拟桌面（含多显示器负坐标）。
fn fit_virtual_screen(hwnd: HWND) -> Result<()> {
    // SAFETY: 纯查询 + 设置窗口位置。
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let cx = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let cy = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        SetWindowPos(
            hwnd,
            None,
            x,
            y,
            cx,
            cy,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        )?;
    }
    Ok(())
}

/// T-M1-03：把窗口嵌到桌面壁纸层（图标之下）。
pub fn embed_to_desktop(hwnd: WindowHandle) -> Result<()> {
    let hw = HWND(hwnd.0 as *mut _);
    // SAFETY: IsWindow 只读。
    if !unsafe { IsWindow(Some(hw)) }.as_bool() {
        bail!("无效窗口句柄：{}", hwnd.0);
    }

    let host = find_host()?;

    // SetParent 在「原父为 NULL」时返回 NULL，windows-rs 会把它当 Err；
    // 用 GetParent 复核真实结果。
    // SAFETY: 两个句柄均有效。
    unsafe {
        let _ = SetParent(hw, Some(host));
    }
    // SAFETY: 只读。
    let actual = unsafe { GetParent(hw) }.unwrap_or_default();
    if actual != host {
        bail!("SetParent 未生效（期望 {:?}，实际 {:?}）", host, actual);
    }

    apply_no_activate_styles(hw)?;
    fit_virtual_screen(hw)?;
    WALLPAPER_HWND.store(hwnd.0, Ordering::SeqCst);
    tracing::info!(hwnd = hwnd.0, "壁纸窗口已嵌入桌面层");
    Ok(())
}

/// T-M1-04：Explorer 重启后重新嵌入。
pub fn reembed() -> Result<()> {
    let raw = WALLPAPER_HWND.load(Ordering::SeqCst);
    if raw == 0 {
        bail!("壁纸窗口尚未登记");
    }
    // SAFETY: 只读。
    if !unsafe { IsWindow(Some(HWND(raw as *mut _))) }.as_bool() {
        bail!("壁纸窗口已销毁，需重建");
    }
    embed_to_desktop(WindowHandle(raw))
}

/// T-M1-04：后台看护线程。宿主 WorkerW 消失（Explorer 重启）时自动重嵌。
pub fn spawn_reembed_watchdog() {
    std::thread::spawn(|| loop {
        std::thread::sleep(Duration::from_secs(2));
        let raw = WALLPAPER_HWND.load(Ordering::SeqCst);
        if raw == 0 {
            continue;
        }
        let hw = HWND(raw as *mut _);
        // SAFETY: 只读查询。
        if !unsafe { IsWindow(Some(hw)) }.as_bool() {
            continue;
        }
        // SAFETY: GetParent / IsWindow 均为只读查询。
        let parent = unsafe { GetParent(hw) }.unwrap_or_default();
        let host_alive = !parent.is_invalid() && unsafe { IsWindow(Some(parent)) }.as_bool();
        if !host_alive {
            match reembed() {
                Ok(()) => tracing::info!("WorkerW 已重建，壁纸重新嵌入成功"),
                Err(e) => tracing::warn!("壁纸重新嵌入失败：{e}"),
            }
        }
    });
}

struct CountCtx {
    n: usize,
}

unsafe extern "system" fn enum_count_workerw(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam 由 workerw_count 传入，指向该栈上存活的 CountCtx。
    let ctx = unsafe { &mut *(lparam.0 as *mut CountCtx) };
    let mut buf = [0u16; 64];
    // SAFETY: buf 长度足够，句柄来自系统枚举。
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len > 0 && String::from_utf16_lossy(&buf[..len as usize]) == "WorkerW" {
        ctx.n += 1;
    }
    BOOL(1)
}

/// 诊断用：统计顶层 WorkerW 数量。
///
/// 现代 Windows（10/11）通常只有 1 个贯穿虚拟桌面的 WorkerW，一个窗口铺满即可覆盖所有屏；
/// 旧版每显示器一个，此时本函数返回值 > 1，需按 T-M1-03 调试路径第 5 步逐屏嵌。
pub fn workerw_count() -> usize {
    let mut ctx = CountCtx { n: 0 };
    // SAFETY: 回调与 ctx 生命周期覆盖本次同步枚举。
    let _ = unsafe {
        EnumWindows(
            Some(enum_count_workerw),
            LPARAM(&mut ctx as *mut _ as isize),
        )
    };
    ctx.n
}
