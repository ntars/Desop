//! `CF_HDROP` 剪贴板写入（T-M4-06「批量拖出」的第二条路）。
//!
//! 资源管理器粘贴文件的行为就是读 `CF_HDROP`：一段 `DROPFILES` 头 + 双 NUL 结尾的
//! UTF-16 路径列表，挂在 `GMEM_MOVEABLE` 全局内存上交给系统。

use std::path::PathBuf;

use anyhow::Result;
use windows::core::BOOL;
use windows::Win32::Foundation::{GlobalFree, HANDLE};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
    IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT,
};
use windows::Win32::UI::Shell::DROPFILES;

/// `CF_HDROP` 的剪贴板格式号（`Win32::System::Ole` 里同名常量需要额外 feature，
/// 这里直接用文档值）。
const CF_HDROP: u32 = 15;

/// 把若干路径写入剪贴板（覆盖原有内容）。
pub fn copy_files(paths: &[PathBuf]) -> Result<()> {
    if paths.is_empty() {
        anyhow::bail!("没有要复制的文件");
    }
    // DROPFILES 头 + 每个路径 UTF-16 + 结尾双 NUL
    let header = std::mem::size_of::<DROPFILES>();
    let mut wide: Vec<u16> = Vec::new();
    for p in paths {
        wide.extend(p.to_string_lossy().encode_utf16());
        wide.push(0);
    }
    wide.push(0);
    let bytes = header + wide.len() * 2;

    // SAFETY: 所有指针都指向本函数申请并校验过的内存；GlobalAlloc 得到的句柄在
    // SetClipboardData 成功后归系统所有，失败路径由我们 GlobalFree。
    unsafe {
        let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes)?;
        let base = GlobalLock(hmem);
        if base.is_null() {
            let _ = GlobalFree(Some(hmem));
            anyhow::bail!("GlobalLock 失败");
        }
        let df = DROPFILES {
            pFiles: header as u32,
            pt: windows::Win32::Foundation::POINT { x: 0, y: 0 },
            fNC: BOOL(0),
            fWide: BOOL(1),
        };
        std::ptr::copy_nonoverlapping(&df as *const _ as *const u8, base as *mut u8, header);
        std::ptr::copy_nonoverlapping(
            wide.as_ptr() as *const u8,
            (base as *mut u8).add(header),
            wide.len() * 2,
        );
        let _ = GlobalUnlock(hmem);

        OpenClipboard(None)?;
        let result = (|| -> Result<()> {
            EmptyClipboard()?;
            if SetClipboardData(CF_HDROP, Some(HANDLE(hmem.0))).is_err() {
                anyhow::bail!("SetClipboardData(CF_HDROP) 失败");
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        if result.is_err() {
            let _ = GlobalFree(Some(hmem));
        }
        result
    }
}

/// `CF_UNICODETEXT`（文档值，`Win32::System::Ole` 里的同名常量要额外 feature）。
const CF_UNICODETEXT: u32 = 13;

/// 密码管理器与 Windows 自己用的「别记录我」标记格式（§6.15）。
///
/// 1Password / KeePass / Bitwarden / Windows Hello 都会在写入密码时挂这个格式，
/// 剪贴板历史看到它就必须跳过——否则历史面板会变成一个明文密码本。
pub const IGNORE_FORMAT: &str = "ExcludeClipboardContentFromMonitorProcessing";

/// 读剪贴板里的纯文本（没有文本返回 `None`）。
pub fn read_text() -> Option<String> {
    // SAFETY: 打开-读取-关闭成对；`GetClipboardData` 返回的句柄归系统所有，
    // 只在本函数内锁定读取，不释放、不跨线程持有。
    unsafe {
        if OpenClipboard(None).is_err() {
            return None;
        }
        let out = (|| -> Option<String> {
            if IsClipboardFormatAvailable(CF_UNICODETEXT).is_err() {
                return None;
            }
            let h = GetClipboardData(CF_UNICODETEXT).ok()?;
            if h.0.is_null() {
                return None;
            }
            let ptr = windows::Win32::System::Memory::GlobalLock(
                windows::Win32::Foundation::HGLOBAL(h.0),
            );
            if ptr.is_null() {
                return None;
            }
            let wide = ptr as *const u16;
            let mut len = 0usize;
            // 上界保护：Unicode 文本理论上可以很大，但剪贴板历史只关心前 64K 字符
            while len < 65536 && *wide.add(len) != 0 {
                len += 1;
            }
            let s = String::from_utf16_lossy(std::slice::from_raw_parts(wide, len));
            let _ = windows::Win32::System::Memory::GlobalUnlock(
                windows::Win32::Foundation::HGLOBAL(h.0),
            );
            Some(s)
        })();
        let _ = CloseClipboard();
        out
    }
}

/// 当前剪贴板是否带「不要记录」标记。
pub fn ignore_marked() -> bool {
    // SAFETY: 只做格式注册与查询，无所有权转移。
    unsafe {
        let name = windows::core::HSTRING::from(IGNORE_FORMAT);
        let fmt = RegisterClipboardFormatW(&name);
        if fmt == 0 {
            return false;
        }
        IsClipboardFormatAvailable(fmt).is_ok()
    }
}

/// 剪贴板序列号：每次内容变化 +1。轮询靠它判「有没有新东西」，
/// 比每次都比较全文便宜得多。
pub fn sequence() -> u32 {
    // SAFETY: 纯查询。
    unsafe { GetClipboardSequenceNumber() }
}

/// 把纯文本写入剪贴板（`CF_UNICODETEXT`，§6.15「点击回填」）。
pub fn write_text(text: &str) -> Result<()> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = wide.len() * 2;
    // SAFETY: 全局内存由我们申请、写满后再交给系统；SetClipboardData 成功后所有权转移。
    unsafe {
        let hmem = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes)?;
        let base = GlobalLock(hmem);
        if base.is_null() {
            let _ = GlobalFree(Some(hmem));
            anyhow::bail!("GlobalLock 失败");
        }
        std::ptr::copy_nonoverlapping(wide.as_ptr() as *const u8, base as *mut u8, bytes);
        let _ = GlobalUnlock(hmem);

        OpenClipboard(None)?;
        let result = (|| -> Result<()> {
            EmptyClipboard()?;
            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))).is_err() {
                anyhow::bail!("SetClipboardData(CF_UNICODETEXT) 失败");
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        if result.is_err() {
            let _ = GlobalFree(Some(hmem));
        }
        result
    }
}
