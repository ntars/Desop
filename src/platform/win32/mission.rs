//! 调度中心：窗口枚举、缩略图、激活/关闭（T-M4-09）。
//!
//! 手册建议 `DwmRegisterThumbnail`；但调度中心窗口是 WebView2，HTML 里没有任何办法
//! 承载 DWM 绘制的缩略图（那是窗口级合成，不进 DOM）。所以这里用
//! `PrintWindow(PW_RENDERFULLCONTENT)` 抓静态 PNG 给前端，按需逐个抓（见 `part_mission_thumb`），
//! 避免一次枚举就阻塞在十几个窗口上。原生子窗口承载 DWM 缩略图记在 `TODO.md`。

use std::collections::HashMap;
use std::sync::Mutex;

use anyhow::Result;
use base64::Engine as _;
use tracing::{debug, warn};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC,
    HGDIOBJ,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindow, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, ShowWindow, GWL_EXSTYLE,
    GW_OWNER, SW_MINIMIZE, SW_RESTORE, WM_CLOSE, WS_EX_TOOLWINDOW,
};

use crate::platform::win32::launcher::exe_path_of_pid;
use crate::platform::window_filter::{should_list, sort_for_display, WindowMeta};
use crate::platform::WindowHandle;

/// 一个候选窗口的完整信息。
#[derive(Debug, Clone)]
pub struct MissionItem {
    pub hwnd: isize,
    pub title: String,
    pub pid: u32,
    pub exe: String,
    pub minimized: bool,
    pub icon: Option<String>,
}

impl MissionItem {
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "hwnd": self.hwnd,
            "title": self.title,
            "pid": self.pid,
            "exe": self.exe,
            "minimized": self.minimized,
            "icon": self.icon,
            "exe_name": self.exe.rsplit(['\\', '/']).next().unwrap_or(&self.exe),
        })
    }
}

fn window_text(hwnd: HWND) -> String {
    // SAFETY: 先问长度再分配；窗口可能在两次调用之间关闭，长度 <=0 时返回空串。
    unsafe {
        let len = GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let n = GetWindowTextW(hwnd, &mut buf);
        String::from_utf16_lossy(&buf[..n.max(0) as usize])
    }
}

fn is_cloaked(hwnd: HWND) -> bool {
    let mut v: u32 = 0;
    // SAFETY: 只读属性，输出缓冲是 u32。
    let hr = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut v as *mut u32 as *mut _,
            std::mem::size_of::<u32>() as u32,
        )
    };
    hr.is_ok() && v != 0
}

fn window_size(hwnd: HWND) -> (i32, i32) {
    let mut r = RECT::default();
    // SAFETY: RECT 是 POD。
    if unsafe { GetWindowRect(hwnd, &mut r) }.is_err() {
        return (0, 0);
    }
    (r.right - r.left, r.bottom - r.top)
}

unsafe extern "system" fn enum_mission(hwnd: HWND, lparam: LPARAM) -> windows::core::BOOL {
    // SAFETY: lparam 指向同步枚举期间存活的 Vec。
    unsafe {
        let out = &mut *(lparam.0 as *mut Vec<MissionItem>);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let (w, h) = window_size(hwnd);
        let style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let meta = WindowMeta {
            title: window_text(hwnd),
            class: String::new(),
            pid,
            visible: IsWindowVisible(hwnd).as_bool(),
            minimized: IsIconic(hwnd).as_bool(),
            has_owner: GetWindow(hwnd, GW_OWNER)
                .map(|h| !h.is_invalid())
                .unwrap_or(true),
            tool_window: style & WS_EX_TOOLWINDOW.0 != 0,
            cloaked: is_cloaked(hwnd),
            width: w,
            height: h,
        };
        let own = std::process::id();
        if should_list(&meta, own) {
            let exe = exe_path_of_pid(pid).unwrap_or_default();
            out.push(MissionItem {
                hwnd: hwnd.0 as isize,
                title: meta.title,
                pid,
                exe,
                minimized: meta.minimized,
                icon: None,
            });
        }
        windows::core::BOOL(1)
    }
}

/// 图标缓存：同一 exe 只提取一次（提取 + mac 化是几十毫秒级）。
static ICONS: Mutex<Option<HashMap<String, String>>> = Mutex::new(None);

fn icon_for(exe: &str) -> Option<String> {
    if exe.is_empty() {
        return None;
    }
    {
        let guard = ICONS.lock().ok()?;
        if let Some(map) = guard.as_ref() {
            if let Some(v) = map.get(exe) {
                return Some(v.clone());
            }
        }
    }
    let img = crate::platform::win32::icon::extract_rgba(std::path::Path::new(exe), 64).ok()?;
    let mut buf = std::io::Cursor::new(Vec::new());
    img.write_to(&mut buf, image::ImageFormat::Png).ok()?;
    let url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(buf.into_inner())
    );
    if let Ok(mut guard) = ICONS.lock() {
        guard
            .get_or_insert_with(HashMap::new)
            .insert(exe.to_string(), url.clone());
    }
    Some(url)
}

/// 枚举所有应出现在调度中心的窗口。
pub fn list() -> Vec<MissionItem> {
    let mut out: Vec<MissionItem> = Vec::new();
    // SAFETY: 回调与 out 的生命周期覆盖本次同步枚举。
    let _ = unsafe { EnumWindows(Some(enum_mission), LPARAM(&mut out as *mut _ as isize)) };
    sort_for_display(&mut out, |i| (i.minimized, i.title.as_str()));
    for it in &mut out {
        it.icon = icon_for(&it.exe);
    }
    debug!(count = out.len(), "调度中心枚举窗口");
    out
}

/// 抓一张缩略图（PNG data URL）。最小化窗口返回 `None`——`PrintWindow` 对它们只有空白，
/// 前端据 `minimized` 显示图标 + 标题。
pub fn thumb(hwnd: WindowHandle, max_w: u32) -> Option<String> {
    let (w, h) = window_size(HWND(hwnd.0 as *mut _));
    if w <= 0 || h <= 0 {
        return None;
    }
    if unsafe { IsIconic(HWND(hwnd.0 as *mut _)) }.as_bool() {
        return None;
    }
    let max_w = max_w.clamp(80, 1920);
    let scale = (max_w as f32 / w as f32).min(1.0);
    let tw = ((w as f32 * scale).round() as i32).max(1);
    let th = ((h as f32 * scale).round() as i32).max(1);

    // SAFETY: 全程使用自建的内存 DC 与 DIB；任何一步失败都走统一清理。
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return None;
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        if mem.is_invalid() || bmp.is_invalid() {
            let _ = ReleaseDC(None, screen);
            return None;
        }
        let old = SelectObject(mem, HGDIOBJ(bmp.0));
        let printed = PrintWindow(
            HWND(hwnd.0 as *mut _),
            mem,
            PRINT_WINDOW_FLAGS(2), // PW_RENDERFULLCONTENT：抓 WebView2/D3D 渲染的内容
        )
        .as_bool();

        let mut img = None;
        if printed {
            let mut bi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h, // 负高度 = 自上而下，省一次翻转
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut buf = vec![0u8; (w as usize) * (h as usize) * 4];
            let lines = GetDIBits(
                mem,
                bmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr() as *mut _),
                &mut bi,
                DIB_RGB_COLORS,
            );
            if lines > 0 {
                // BGRA → RGBA
                for px in buf.chunks_exact_mut(4) {
                    px.swap(0, 2);
                }
                if let Some(raw) = image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                    let small = image::imageops::resize(
                        &raw,
                        tw as u32,
                        th as u32,
                        image::imageops::FilterType::Triangle,
                    );
                    let mut png = std::io::Cursor::new(Vec::new());
                    if small.write_to(&mut png, image::ImageFormat::Png).is_ok() {
                        img = Some(format!(
                            "data:image/png;base64,{}",
                            base64::engine::general_purpose::STANDARD.encode(png.into_inner())
                        ));
                    }
                }
            }
        } else {
            warn!(hwnd = hwnd.0, "PrintWindow 失败，该窗口只能显示图标");
        }

        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bmp.0));
        let _ = DeleteDC(mem);
        let _ = ReleaseDC(None, screen);
        img
    }
}

/// 激活窗口（最小化则先恢复）。
pub fn activate(hwnd: WindowHandle) -> Result<()> {
    // SAFETY: 句柄来自枚举，调用方负责它在调用期间仍有效。
    unsafe {
        let h = HWND(hwnd.0 as *mut _);
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = windows::Win32::UI::WindowsAndMessaging::BringWindowToTop(h);
        let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(h);
    }
    Ok(())
}

pub fn minimize(hwnd: WindowHandle) -> Result<()> {
    // SAFETY: 标准窗口操作。
    unsafe {
        let _ = ShowWindow(HWND(hwnd.0 as *mut _), SW_MINIMIZE);
    }
    Ok(())
}

pub fn close(hwnd: WindowHandle) -> Result<()> {
    // SAFETY: PostMessageW 只投递，不等对方处理。
    unsafe {
        let _ = PostMessageW(Some(HWND(hwnd.0 as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    Ok(())
}

/// 把前台窗口送进调度中心（三指上滑时如果只想要「当前窗口」也能用）。
pub fn foreground() -> Option<isize> {
    let h = unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() };
    if h.is_invalid() {
        None
    } else {
        Some(h.0 as isize)
    }
}

// 让编译器检查 HDC/HBITMAP 的无效态判断写法（is_invalid 需要具体类型）。
#[allow(dead_code)]
fn _assert_types(_: HDC, _: HBITMAP) {}
