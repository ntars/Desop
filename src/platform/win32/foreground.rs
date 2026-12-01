//! 前台窗口跟踪与菜单读取（T-M3-02、T-M3-03）。
//!
//! T-M3-02：`SetWinEventHook(EVENT_SYSTEM_FOREGROUND, ...)`，系统级钩子，
//!          `WINEVENT_OUTOFCONTEXT` 不注入目标进程，回调在自己的钩子线程上跑。
//! T-M3-03：`GetMenu` + `GetMenuItemCount` + `GetMenuStringW`，
//!          对带子菜单的项递归一层（Windows 菜单嵌套通常 ≤2，够用）。

use std::sync::{Mutex, OnceLock};

use anyhow::Result;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetForegroundWindow, GetMenu, GetMenuItemCount, GetMenuItemInfoW,
    GetMenuStringW, GetMessageW, GetSubMenu, GetWindowTextW, GetWindowThreadProcessId,
    IsWindowVisible, TranslateMessage, EVENT_SYSTEM_FOREGROUND, MENUITEMINFOW, MF_BYPOSITION,
    MIIM_ID, MSG, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};

use super::{FrontApp, FrontCallback, MenuEntry};

static CALLBACKS: OnceLock<Mutex<Vec<FrontCallback>>> = OnceLock::new();

fn callbacks() -> &'static Mutex<Vec<FrontCallback>> {
    CALLBACKS.get_or_init(|| Mutex::new(Vec::new()))
}

/// 去掉助记符 `&`：`&File` → `File`，`文件(&F)` → `文件(F)`。
pub fn strip_mnemonic(s: &str) -> String {
    s.replace('&', "")
}

fn window_text(h: HWND) -> String {
    let mut buf = [0u16; 512];
    // SAFETY: 缓冲区栈上固定长度，GetWindowTextW 最多写入 buf.len()。
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n as usize])
}

fn pid_of(h: HWND) -> u32 {
    let mut pid = 0u32;
    // SAFETY: 第二个参数可空。
    unsafe {
        GetWindowThreadProcessId(h, Some(&mut pid));
    }
    pid
}

/// 进程可执行文件名（不含目录、原样大小写）。
fn process_name(h: HWND) -> String {
    let pid = pid_of(h);
    if pid == 0 {
        return String::new();
    }
    // SAFETY: 只请求查询权限，句柄用完立即关闭。
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return String::new();
        };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let r = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            windows::core::PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = windows::Win32::Foundation::CloseHandle(handle);
        if r.is_err() {
            return String::new();
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        full.rsplit(['\\', '/']).next().unwrap_or("").to_string()
    }
}

/// 当前前台应用；前台是桌面/任务栏时返回空结构。
pub fn current() -> FrontApp {
    // SAFETY: 纯查询。
    let h = unsafe { GetForegroundWindow() };
    if h.0.is_null() {
        return FrontApp::default();
    }
    FrontApp {
        process: process_name(h),
        title: window_text(h),
        hwnd: h.0 as isize,
    }
}

fn menu_entries(
    menu: windows::Win32::UI::WindowsAndMessaging::HMENU,
    depth: u32,
) -> Vec<MenuEntry> {
    if depth > 2 {
        return Vec::new();
    }
    // SAFETY: GetMenuItemCount 对非法 menu 返回 -1。
    let count = unsafe { GetMenuItemCount(Some(menu)) };
    if count <= 0 {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(count as usize);
    for i in 0..count {
        let mut buf = [0u16; 256];
        // SAFETY: MF_BYPOSITION 表示按位置；缓冲区长度显式给出。
        let n = unsafe { GetMenuStringW(menu, i as u32, Some(&mut buf), MF_BYPOSITION) };
        let label = strip_mnemonic(&String::from_utf16_lossy(&buf[..n as usize]));

        let mut info = MENUITEMINFOW {
            cbSize: std::mem::size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_ID,
            ..Default::default()
        };
        // SAFETY: info 的 cbSize/fMask 已填好，指针指向栈上结构体。
        unsafe {
            let _ = GetMenuItemInfoW(menu, i as u32, true, &mut info);
        }

        // SAFETY: GetSubMenu 对非弹出项返回空句柄。
        let sub = unsafe { GetSubMenu(menu, i) };
        let children = if sub.0.is_null() {
            None
        } else {
            Some(menu_entries(sub, depth + 1))
        };

        if label.is_empty() && children.is_none() {
            continue;
        }
        out.push(MenuEntry {
            label,
            enabled: true,
            id: info.wID,
            children,
        });
    }
    out
}

/// 读当前前台窗口的菜单栏（T-M3-03）。记事本 → 文件 / 编辑 / 查看 / 帮助。
pub fn foreground_menus() -> Vec<MenuEntry> {
    // SAFETY: 纯查询。
    let h = unsafe { GetForegroundWindow() };
    if h.0.is_null() || !unsafe { IsWindowVisible(h) }.as_bool() {
        return Vec::new();
    }
    // SAFETY: 无菜单的窗口返回空句柄。
    let menu = unsafe { GetMenu(h) };
    if menu.0.is_null() {
        return Vec::new();
    }
    menu_entries(menu, 0)
}

/// 订阅前台变化（T-M3-02）。钩子线程持有消息循环，进程存活期间常驻。
pub fn subscribe(cb: FrontCallback) -> Result<()> {
    let first = {
        let mut list = callbacks().lock().expect("回调表被毒化");
        let first = list.is_empty();
        list.push(cb);
        first
    };
    if !first {
        return Ok(());
    }

    std::thread::Builder::new()
        .name("desop-foreground-hook".into())
        .spawn(|| {
            // SAFETY: 回调签名与 WINEVENTPROC 一致；OUTOFCONTEXT 时系统在钩子线程调用。
            let hook: HWINEVENTHOOK = unsafe {
                SetWinEventHook(
                    EVENT_SYSTEM_FOREGROUND,
                    EVENT_SYSTEM_FOREGROUND,
                    None,
                    Some(foreground_proc),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if hook.0.is_null() {
                tracing::warn!("SetWinEventHook 失败，前台跟踪降级为轮询");
                return;
            }
            let mut msg = MSG::default();
            // SAFETY: 标准消息循环；GetMessageW 返回 >0 继续。
            unsafe {
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let _ = UnhookWinEvent(hook);
            }
        })?;
    Ok(())
}

unsafe extern "system" fn foreground_proc(
    _hook: HWINEVENTHOOK,
    _event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let app = current();
    let guard = callbacks().lock();
    if let Ok(list) = guard {
        for cb in list.iter() {
            cb(&app);
        }
    }
}
