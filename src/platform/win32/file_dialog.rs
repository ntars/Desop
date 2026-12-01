//! 系统文件选择框（T-M2-09）。
//!
//! 用 `GetOpenFileNameW`（comdlg32）而不是前端 `<input type="file">`：
//! WebView2 处于安全上下文，前端拿到的是 `C:\fakepath\xxx.png` 这类假路径，
//! 真正要用它当图标源必须拿到磁盘上的真实路径。

use std::path::PathBuf;

use anyhow::Result;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 弹出「选择图片」对话框；用户取消时返回 `Ok(None)`。
pub fn pick_image(title: &str) -> Result<Option<PathBuf>> {
    pick_file(title, &IMAGE_FILTERS)
}

/// 默认的图片过滤器（Dock 自定义图标用）。
const IMAGE_FILTERS: [(&str, &str); 1] = [("图片", "*.png;*.jpg;*.jpeg;*.bmp;*.webp")];

/// 通用文件选择。`filters` 是 `(显示名, 通配符)` 列表，通配符用 `;` 分隔。
///
/// Win32 的 `lpstrFilter` 是「名\0模式\0名\0模式\0\0」的连续 UTF-16 串。
pub fn pick_file(title: &str, filters: &[(&str, &str)]) -> Result<Option<PathBuf>> {
    let mut filter: Vec<u16> = Vec::new();
    for (name, pattern) in filters {
        filter.extend(name.encode_utf16());
        filter.push(0);
        filter.extend(pattern.encode_utf16());
        filter.push(0);
    }
    filter.push(0);
    let title_w = wide(title);
    let mut buf = vec![0u16; 4096];

    // SAFETY: OPENFILENAMEW 是纯 C 结构，全零即合法初值；
    // 下面的指针都指向本函数栈/堆上存活的缓冲区，调用期间不会失效。
    let mut ofn: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter = PCWSTR(filter.as_ptr());
    ofn.lpstrFile = PWSTR(buf.as_mut_ptr());
    ofn.nMaxFile = buf.len() as u32;
    ofn.lpstrTitle = PCWSTR(title_w.as_ptr());
    ofn.Flags = OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST | OFN_EXPLORER;

    // SAFETY: 参数结构与缓冲区均在本作用域内有效，满足 API 契约。
    let ok = unsafe { GetOpenFileNameW(&mut ofn) };
    if !ok.as_bool() {
        // 取消与出错都走这里；错误码由 CommDlgExtendedError 提供，图标场景不必区分。
        return Ok(None);
    }

    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    if len == 0 {
        return Ok(None);
    }
    Ok(Some(PathBuf::from(String::from_utf16_lossy(&buf[..len]))))
}
