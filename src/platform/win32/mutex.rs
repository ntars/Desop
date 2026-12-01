//! 主进程存活互斥体（§6.10）。
//!
//! 主进程启动时创建 `Global\DesopMainRunning`，句柄持有到进程结束；
//! 守护进程用 `OpenMutexW` 判断这个对象还在不在——在就说明主进程活着。
//!
//! 为什么用互斥体而不是「查 pid」：pid 会被复用。守护拿到的是启动时记录的 pid，
//! 主进程崩溃后很快可能有别的进程占到这个 pid，`OpenProcess` 会返回「活着」，
//! 于是守护永远不拉起。命名互斥体由内核在最后一个句柄关闭时自动销毁，
//! 没有复用问题。
//!
//! `Global\` 前缀让互斥体跨会话可见（守护可能在不同会话里跑）。
//! 普通用户会话创建 Global 对象一般允许；若被拒绝，回落到 `Local\`，
//! 此时守护只能在同一会话里判断——这是降级，不是失败。

use windows::core::HSTRING;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{CreateMutexW, OpenMutexW, SYNCHRONIZATION_ACCESS_RIGHTS};

use anyhow::Result;

/// 首选名（跨会话）。
pub const GLOBAL_NAME: &str = r"Global\DesopMainRunning";
/// 降级名（当前会话）。
pub const LOCAL_NAME: &str = r"Local\DesopMainRunning";

/// 已创建的互斥体句柄。必须全程持有——句柄一关，内核对象就销毁，
/// 守护会误判主进程已退出。
static HELD: std::sync::OnceLock<isize> = std::sync::OnceLock::new();

/// 实际在用的名字（创建成功后写回）。
static USED_NAME: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();

/// 创建（或复用）主进程互斥体。重复调用是安全的：第二次会拿到
/// `ERROR_ALREADY_EXISTS`，但句柄同样有效。
pub fn create_main_mutex() -> Result<()> {
    if HELD.get().is_some() {
        return Ok(());
    }
    for name in [GLOBAL_NAME, LOCAL_NAME] {
        let h: HANDLE = unsafe { CreateMutexW(None, false, &HSTRING::from(name))? };
        if !h.is_invalid() {
            let _ = HELD.set(h.0 as isize);
            let _ = USED_NAME.set(name);
            return Ok(());
        }
    }
    anyhow::bail!("CreateMutexW 失败：Global 与 Local 都拿不到句柄")
}

/// 互斥体是否还在（守护侧调用；不需要 pid）。
pub fn main_mutex_exists() -> bool {
    // 先查创建时实际用到的那个名字，再兜底查另一个
    let order: [&str; 2] = match USED_NAME.get() {
        Some(&GLOBAL_NAME) => [GLOBAL_NAME, LOCAL_NAME],
        Some(_) => [LOCAL_NAME, GLOBAL_NAME],
        None => [GLOBAL_NAME, LOCAL_NAME],
    };
    order.iter().any(|name| {
        let h: Result<HANDLE, _> = unsafe {
            OpenMutexW(
                SYNCHRONIZATION_ACCESS_RIGHTS(0x0010_0000),
                false,
                &HSTRING::from(*name),
            )
        };
        match h {
            Ok(handle) if !handle.is_invalid() => {
                unsafe {
                    let _ = CloseHandle(handle);
                }
                true
            }
            _ => false,
        }
    })
}

/// 当前进程是否就是互斥体持有者（主进程自检用）。
pub fn holding() -> bool {
    HELD.get().is_some()
}
