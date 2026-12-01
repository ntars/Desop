//! 图标提取（T-M2-02）。
//!
//! `SHGetFileInfoW` 拿 `HICON` → 用 DIB section 把图标画成 32bpp BGRA → 读回 RGBA →
//! 交给 `parts::icon_mac::macify` 做 Lanczos 放大 + 圆角。
//!
//! 为什么不用 `IShellItemImageFactory`：它要 COM + 每图一次 shell 查询，
//! 而 `SHGetFileInfoW` 对 `.lnk` / `.exe` / 文件夹都能直接出 32×32 大图标，
//! 128 的统一尺寸由 Lanczos 放大保证（手册 §6.2 明确允许小于 128 时放大）。

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use anyhow::{bail, Result};
use image::RgbaImage;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ,
};
use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_NORMAL;
use windows::Win32::UI::Shell::{SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, DrawIconEx, DI_NORMAL, HICON};

/// 提取并转换为 RGBA（未做 mac 化，尺寸由调用方决定）。
pub fn extract_rgba(path: &Path, size: u32) -> Result<RgbaImage> {
    let wide: Vec<u16> = OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let mut shfi = SHFILEINFOW::default();
    // SAFETY: wide 以 NUL 结尾且在本函数内存活；shfi 是有效可写结构。
    let r = unsafe {
        SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_ATTRIBUTE_NORMAL,
            Some(&mut shfi),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        )
    };
    if r == 0 || shfi.hIcon.is_invalid() {
        bail!("SHGetFileInfoW 未返回图标：{}", path.display());
    }

    // SAFETY: hIcon 由 SHGetFileInfoW 分配，转换后立即销毁。
    let img = unsafe { hicon_to_rgba(shfi.hIcon, size) };
    // SAFETY: 同上，句柄归本函数所有。
    unsafe {
        let _ = DestroyIcon(shfi.hIcon);
    }
    img
}

// SAFETY: 调用方保证 `icon` 是 SHGetFileInfoW 返回的有效句柄，且调用期间不销毁。
unsafe fn hicon_to_rgba(icon: HICON, size: u32) -> Result<RgbaImage> {
    // SAFETY: GDI 句柄成对创建/释放；ppv_bits 指向 CreateDIBSection 分配的像素区。
    unsafe {
        let screen: HDC = GetDC(Some(HWND(std::ptr::null_mut())));
        if screen.is_invalid() {
            bail!("GetDC 失败");
        }
        let mem: HDC = CreateCompatibleDC(Some(screen));
        if mem.is_invalid() {
            ReleaseDC(Some(HWND(std::ptr::null_mut())), screen);
            bail!("CreateCompatibleDC 失败");
        }

        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = size as i32;
        // 负高度 = top-down，读出的行序与图像坐标一致
        bmi.bmiHeader.biHeight = -(size as i32);
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB.0;

        let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let dib: HBITMAP = CreateDIBSection(Some(mem), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)?;
        if dib.is_invalid() || bits.is_null() {
            let _ = DeleteDC(mem);
            ReleaseDC(Some(HWND(std::ptr::null_mut())), screen);
            bail!("CreateDIBSection 失败");
        }

        let old: HGDIOBJ = SelectObject(mem, dib.into());
        DrawIconEx(
            mem,
            0,
            0,
            icon,
            size as i32,
            size as i32,
            0,
            None,
            DI_NORMAL,
        )?;
        SelectObject(mem, old);

        let raw = std::slice::from_raw_parts(bits as *const u8, (size * size * 4) as usize);
        let mut img = RgbaImage::new(size, size);
        let mut any_alpha = false;
        for (i, px) in img.pixels_mut().enumerate() {
            let b = raw[i * 4];
            let g = raw[i * 4 + 1];
            let r = raw[i * 4 + 2];
            let a = raw[i * 4 + 3];
            if a != 0 {
                any_alpha = true;
            }
            *px = image::Rgba([r, g, b, a]);
        }
        // 老式 24bpp 图标画进 DIB 后 alpha 全 0：用「非黑即不透明」兜底
        if !any_alpha {
            for px in img.pixels_mut() {
                let visible = px[0] as u16 + px[1] as u16 + px[2] as u16 > 0;
                px[3] = if visible { 255 } else { 0 };
            }
        }

        let _ = DeleteObject(dib.into());
        let _ = DeleteDC(mem);
        ReleaseDC(Some(HWND(std::ptr::null_mut())), screen);
        Ok(img)
    }
}
