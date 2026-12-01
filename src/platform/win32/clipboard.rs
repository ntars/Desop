//! `CF_HDROP` 剪贴板写入（T-M4-06「批量拖出」的第二条路）。
//!
//! 资源管理器粘贴文件的行为就是读 `CF_HDROP`：一段 `DROPFILES` 头 + 双 NUL 结尾的
//! UTF-16 路径列表，挂在 `GMEM_MOVEABLE` 全局内存上交给系统。

use std::path::PathBuf;

use anyhow::Result;
use windows::core::BOOL;
use windows::Win32::Foundation::{GlobalFree, HANDLE};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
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
