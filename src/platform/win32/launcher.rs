//! 启动与运行状态检测（T-M2-05 / T-M2-06）。
//!
//! 启动走 `ShellExecuteW`（能吃 .lnk、文件夹、URL，且尊重 shell 关联设置）。
//! 运行检测走「可见顶层窗口 → 进程 → 可执行文件全路径」的匹配，
//! 比只查进程名可靠：同名的多个实例、绿色版改名都能分辨。

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;

use anyhow::{bail, Result};
use windows::core::{w, BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SW_SHOWNORMAL,
};

fn to_wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// T-M2-05：启动一个路径（.lnk / .exe / 文件夹 / URL）。
pub fn launch(path: &Path, args: Option<&str>, cwd: Option<&Path>) -> Result<()> {
    let as_str = path.to_string_lossy();
    if !crate::platform::launch_precheck(&as_str, path.exists()) {
        bail!("路径不存在：{}", path.display());
    }
    let file = to_wide(path.as_os_str());
    let params = args.map(|a| to_wide(OsStr::new(a)));
    let dir = cwd.map(|d| to_wide(d.as_os_str()));

    // SAFETY: 所有 PCWSTR 都指向本函数内以 NUL 结尾、生命周期覆盖调用的 Vec<u16>。
    let r = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(file.as_ptr()),
            match &params {
                Some(v) => PCWSTR(v.as_ptr()),
                None => PCWSTR::null(),
            },
            match &dir {
                Some(v) => PCWSTR(v.as_ptr()),
                None => PCWSTR::null(),
            },
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW 返回值 > 32 表示成功
    let code = r.0 as isize;
    if code <= 32 {
        bail!("ShellExecuteW 失败，返回码 {code}（{}）", path.display());
    }
    tracing::info!(path = %path.display(), "已启动");
    Ok(())
}

struct PidCtx {
    pids: Vec<u32>,
    /// true 时只收集「可见但已最小化」的窗口（T-M2-14 的运行点计数用）
    minimized_only: bool,
}

unsafe extern "system" fn enum_collect_visible(hwnd: HWND, lparam: LPARAM) -> BOOL {
    // SAFETY: lparam 指向本函数调用栈上存活的 PidCtx。
    let ctx = unsafe { &mut *(lparam.0 as *mut PidCtx) };
    // SAFETY: 只读查询。
    unsafe {
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        // 排除桌面/任务栏这类外壳窗口
        let mut buf = [0u16; 64];
        let n = GetClassNameW(hwnd, &mut buf);
        if n > 0 {
            let class = String::from_utf16_lossy(&buf[..n as usize]);
            if matches!(
                class.as_str(),
                "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd"
            ) {
                return BOOL(1);
            }
        }
        if ctx.minimized_only && !IsIconic(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid != 0 && !ctx.pids.contains(&pid) {
            ctx.pids.push(pid);
        }
    }
    BOOL(1)
}

pub(crate) fn exe_path_of_pid(pid: u32) -> Option<String> {
    // SAFETY: 句柄成对释放；缓冲区长度按 API 约定传入。
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(handle);
        r.ok()?;
        Some(
            String::from_utf16_lossy(&buf[..len as usize])
                .to_lowercase()
                .replace('/', "\\"),
        )
    }
}

/// T-M2-06：当前有可见窗口的进程可执行文件全路径（小写、反斜杠）。
pub fn running_executables() -> Vec<String> {
    collect(false)
        .into_iter()
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// 当前有可见窗口、且窗口处于最小化状态的进程可执行文件全路径。
pub fn minimized_executables() -> Vec<String> {
    collect(true)
}

fn collect(minimized_only: bool) -> Vec<String> {
    let mut ctx = PidCtx {
        pids: Vec::new(),
        minimized_only,
    };
    // SAFETY: 回调与 ctx 生命周期覆盖本次同步枚举。
    let _ = unsafe {
        EnumWindows(
            Some(enum_collect_visible),
            LPARAM(&mut ctx as *mut _ as isize),
        )
    };
    ctx.pids
        .into_iter()
        .filter_map(exe_path_of_pid)
        .map(|p| p.to_lowercase().replace('/', "\\"))
        .collect()
}
