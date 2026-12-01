//! DPI（T-M1-07）：Per-Monitor V2 + 逐窗口缩放系数。
//!
//! 硬性时序：`SetProcessDpiAwarenessContext` 必须在**创建任何窗口之前**调用，
//! 否则 Windows 会忽略（返回 ERROR_ACCESS_DENIED）。因此在 `on_startup`
//! 的第一行、任何 `WebviewWindowBuilder::build()` 之前执行。

use anyhow::{bail, Result};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

use crate::platform::fullscreen_geom::scale_from_dpi;
use crate::platform::WindowHandle;

/// ERROR_ACCESS_DENIED：清单已声明过 DPI 感知，属「已达成」而非失败。
const ERROR_ACCESS_DENIED: i32 = 0x8007_0005u32 as i32;

pub fn enable_per_monitor_v2() -> Result<()> {
    // SAFETY: 进程级一次性设置，无指针参数。
    let r = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    match r {
        Ok(()) => {
            tracing::info!("DPI 感知已设为 Per-Monitor V2");
            Ok(())
        }
        Err(e) if e.code().0 == ERROR_ACCESS_DENIED => {
            tracing::info!("DPI 感知已被清单声明，跳过设置");
            Ok(())
        }
        Err(e) => bail!("设置 Per-Monitor V2 失败：{e}"),
    }
}

pub fn scale_of(hwnd: WindowHandle) -> Result<f64> {
    if hwnd.0 == 0 {
        bail!("无效窗口句柄");
    }
    // SAFETY: 只读查询。
    let dpi = unsafe { GetDpiForWindow(HWND(hwnd.0 as *mut _)) };
    if dpi == 0 {
        bail!("GetDpiForWindow 返回 0");
    }
    Ok(scale_from_dpi(dpi))
}
