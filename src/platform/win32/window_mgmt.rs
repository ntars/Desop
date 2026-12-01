//! 窗口管理：层级、吸附、最小化到 Dock（T-M2-01 / T-M4 吸附）。
//!
//! Dock / 小组件这类「贴上桌面」的窗口需要压在普通应用之下，但又不能进 Alt-Tab。
//! Win32 没有 `always_on_bottom`，只有 `SetWindowPos(HWND_BOTTOM)`——它是**一次性**的，
//! 之后任何应用激活都会盖上来；因此还需要在 `WM_WINDOWPOSCHANGING` 或前台切换时重压。
//! 本轮（M2）先做一次性压底 + 全屏隐藏，重压逻辑留到 M4 与全屏检测接在一起。

use anyhow::Result;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, DeleteObject, SetWindowRgn, HGDIOBJ, RGN_OR,
};
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SetWindowPos, HWND_BOTTOM, HWND_TOPMOST, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
};

use crate::platform::snap_geom::{self, Rect};
use crate::platform::{tiles, SnapZone, WindowHandle};

/// 压到 z-order 最底（不抢焦点、不改尺寸位置）。
pub fn send_to_bottom(hwnd: WindowHandle) -> Result<()> {
    if hwnd.0 == 0 {
        return Ok(());
    }
    // SAFETY: 只读句柄 + 位置标志，不移动不缩放。
    unsafe {
        SetWindowPos(
            HWND(hwnd.0 as *mut _),
            Some(HWND_BOTTOM),
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

/// 主屏逻辑尺寸与缩放比 `(宽, 高, scale)`。
///
/// Tauri 的窗口构建 API 收的是**逻辑像素**，而 `GetSystemMetrics` 给的是物理像素，
/// 必须除一次 `dpi / 96`，否则 150% 缩放下 Dock 会跑到屏幕外。
pub fn primary_screen_logical() -> Result<(f64, f64, f64)> {
    // SAFETY: 只读系统度量。
    let (w, h) = unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) };
    // SAFETY: 无参数纯查询。
    let dpi = unsafe { GetDpiForSystem() };
    let scale = crate::platform::fullscreen_geom::scale_from_dpi(dpi);
    Ok((w as f64 / scale, h as f64 / scale, scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_from_dpi_is_96_based() {
        assert!((crate::platform::fullscreen_geom::scale_from_dpi(96) - 1.0).abs() < 1e-9);
        assert!((crate::platform::fullscreen_geom::scale_from_dpi(144) - 1.5).abs() < 1e-9);
    }
}

/// 把窗口的「可点击/可绘制区域」裁成若干矩形（T-M3-08）。
///
/// 小组件用单个全屏透明窗口承载，若不裁剪，整屏都会吃掉鼠标事件——
/// 用户点桌面图标会点到这个窗口上。`SetWindowRgn` 之后只有矩形并集内的事件进得来。
///
/// `rects` 为**逻辑像素** `(x, y, w, h)`，内部按 `scale` 换成物理像素。
/// 空列表 = 整窗不可点（区域退化为屏幕外 1×1）。
/// 顶部居中的逻辑矩形 → 物理像素后落到窗口（T-M4-01 胶囊展开/收起改尺寸）。
///
/// `screen_w` 传逻辑宽度（`primary_screen_logical` 的返回值），这里统一乘 DPI 缩放。
pub fn place_top_center(
    hwnd: WindowHandle,
    top_offset: f64,
    width: f64,
    height: f64,
    screen_w: f64,
    scale: f64,
) -> Result<()> {
    if hwnd.0 == 0 {
        return Ok(());
    }
    let x = ((screen_w - width) / 2.0).max(0.0);
    let px = (x * scale).round() as i32;
    let py = (top_offset * scale).round() as i32;
    let pw = (width * scale).round() as i32;
    let ph = (height * scale).round() as i32;
    // SAFETY: 只改尺寸位置，SWP_NOACTIVATE 保证不抢焦点；HWND_TOPMOST 维持灵动岛层级。
    unsafe {
        SetWindowPos(
            HWND(hwnd.0 as *mut _),
            Some(HWND_TOPMOST),
            px,
            py,
            pw,
            ph,
            SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

pub fn set_click_region(
    hwnd: WindowHandle,
    rects: &[(i32, i32, u32, u32)],
    scale: f64,
) -> Result<()> {
    if hwnd.0 == 0 {
        return Ok(());
    }
    let s = if scale > 0.0 { scale } else { 1.0 };
    let hwnd = HWND(hwnd.0 as *mut _);

    // SAFETY: 全部为 GDI 区域操作；每个临时区域用完即删，不泄漏。
    unsafe {
        let combined = CreateRectRgn(0, 0, 0, 0);
        if combined.is_invalid() {
            anyhow::bail!("CreateRectRgn 失败");
        }
        let mut any = false;
        for &(x, y, w, h) in rects {
            if w == 0 || h == 0 {
                continue;
            }
            let l = (x as f64 * s).round() as i32;
            let t = (y as f64 * s).round() as i32;
            let r = ((x + w as i32) as f64 * s).round() as i32;
            let b = ((y + h as i32) as f64 * s).round() as i32;
            let one = CreateRectRgn(l, t, r, b);
            if one.is_invalid() {
                continue;
            }
            let _ = CombineRgn(Some(combined), Some(combined), Some(one), RGN_OR);
            let _ = DeleteObject(HGDIOBJ(one.0));
            any = true;
        }
        if !any {
            // 区域为空：移出屏幕，等价于整窗不接收鼠标
            let _ = DeleteObject(HGDIOBJ(combined.0));
            let empty = CreateRectRgn(-1, -1, 0, 0);
            let _ = SetWindowRgn(hwnd, Some(empty), true);
            return Ok(());
        }
        // SetWindowRgn 成功后区域归系统所有，不能再删
        if SetWindowRgn(hwnd, Some(combined), true) == 0 {
            let _ = DeleteObject(HGDIOBJ(combined.0));
            anyhow::bail!("SetWindowRgn 失败");
        }
    }
    Ok(())
}

// ───────────────────────── M4：吸附 / 磁贴 ─────────────────────────

/// 窗口所在显示器的工作区（已排除任务栏）。
pub fn work_area_of(hwnd: WindowHandle) -> Result<Rect> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    let h = HWND(hwnd.0 as *mut _);
    // SAFETY: MONITORINFO 是 POD，cbSize 必须先填；句柄为调用方给的窗口。
    unsafe {
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut info).as_bool() {
            anyhow::bail!("GetMonitorInfoW 失败");
        }
        let RECT {
            left,
            top,
            right,
            bottom,
        } = info.rcWork;
        Ok(Rect::new(left, top, right - left, bottom - top))
    }
}

/// 窗口外框（含阴影的扩展框不算：吸附按可见边界对齐）。
pub fn window_rect(hwnd: WindowHandle) -> Result<Rect> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let mut r = RECT::default();
    // SAFETY: 只读几何，RECT 是 POD。
    unsafe {
        GetWindowRect(HWND(hwnd.0 as *mut _), &mut r)?;
    }
    Ok(Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top))
}

/// 移动并缩放窗口（不动 z 序、不抢焦点）。
pub fn move_resize(hwnd: WindowHandle, r: Rect) -> Result<()> {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER};
    // SAFETY: 显式给出四个几何参数，不依赖任何全局状态。
    unsafe {
        SetWindowPos(
            HWND(hwnd.0 as *mut _),
            None,
            r.x,
            r.y,
            r.w,
            r.h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        )?;
    }
    Ok(())
}

/// 吸附到 `zone`：已在该位置则不重复移动（否则用户每次松手都会触发一次窗口动画）。
pub fn snap_zone(hwnd: WindowHandle, zone: SnapZone) -> Result<()> {
    let work = work_area_of(hwnd)?;
    let cur = window_rect(hwnd).unwrap_or(work);
    if snap_geom::already_snapped(cur, zone, work) {
        return Ok(());
    }
    let want = snap_geom::zone_rect(zone, work);
    tracing::debug!(?zone, ?want, "窗口吸附");
    move_resize(hwnd, want)
}

/// 按预设布局摆放一组窗口。返回实际摆了几个（格子比窗口多时只摆前面的）。
pub fn apply_tiles(targets: &[WindowHandle], layout: &str, gap: i32) -> Result<usize> {
    let Some(first) = targets.first() else {
        return Ok(0);
    };
    let work = work_area_of(*first)?;
    let cells = tiles::layout_rects(layout, work, gap);
    let mut n = 0;
    for (hwnd, cell) in targets.iter().zip(cells.iter()) {
        if move_resize(*hwnd, *cell).is_ok() {
            n += 1;
        }
    }
    tracing::info!(layout, placed = n, "磁贴布局应用");
    Ok(n)
}

#[cfg(test)]
mod tests {
    // 本模块的函数都要真窗口，单测留空；几何数学在 `platform::snap_geom` / `platform::tiles`。
}
