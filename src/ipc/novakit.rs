//! NovaKit 联动（D-08 / R-DES-18）：只走命名管道，不直接操作 NovaKit 的文件。
//!
//! 管道名：`\\.\pipe\novakit-ipc`；协议 JSON Lines。
//! 管道不存在时优雅降级：Dock 图标点击直接启动 NovaKit 主程序。
//!
//! 超时策略（§6.14）：管道连接/读写统一使用 500ms 超时，避免阻塞主线程。
//! 降级语义：管道不可用时（不存在/连接失败/超时），调用 `NovaKit.exe` 主程序。

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\novakit-ipc";
pub const PIPE_TIMEOUT_MS: u64 = 500;

#[derive(Debug, Clone, Serialize)]
pub struct Request {
    pub id: u64,
    pub method: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Response {
    pub id: u64,
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolInfo {
    pub id: String,
    pub name: String,
}

/// M0 空壳：M4/M5 接命名管道。
pub struct NovaKitClient {
    next_id: u64,
}

impl NovaKitClient {
    pub fn new() -> Self {
        Self { next_id: 1 }
    }

    pub fn next_request(&mut self, method: &str, params: serde_json::Value) -> Request {
        let id = self.next_id;
        self.next_id += 1;
        Request {
            id,
            method: method.to_owned(),
            params,
        }
    }

    pub fn is_available(&self) -> bool {
        false
    }
}

impl Default for NovaKitClient {
    fn default() -> Self {
        Self::new()
    }
}

/// 尝试通过命名管道连接 NovaKit，带 500ms 超时。
/// 成功返回 `Ok(())`；失败（管道不存在/连接失败/超时）返回降级错误。
/// 调用方应捕获错误并执行降级逻辑（直接启动 NovaKit 主程序）。
pub fn ping() -> Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::io::{AsRawHandle, RawHandle};
        use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
        use windows::Win32::System::Pipes::{
            ConnectNamedPipe, CreateFileW, FILE_FLAG_OVERLAPPED, FILE_READ_DATA, FILE_WRITE_DATA,
            PIPE_ACCESS_DUPLEX, PIPE_TYPE_MESSAGE, PIPE_WAIT,
        };

        // 尝试打开命名管道，带超时处理
        let pipe_path = format!(r"\\.\{}\0", PIPE_NAME);

        // 使用 CreateFileW 打开管道
        let handle_result = unsafe {
            CreateFileW(
                windows::core::PCWSTR::from_str(&pipe_path),
                FILE_READ_DATA.0 | FILE_WRITE_DATA.0,
                0, // default sharing
                None,
                windows::Win32::Foundation::OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED.0, // 异步模式，配合超时
                HANDLE::default(),
            )
        };

        match handle_result {
            Ok(handle) => {
                // 管道打开成功，尝试连接（带超时）
                let result = connect_with_timeout(handle);
                match result {
                    Ok(()) => {
                        // 连接成功，关闭句柄并返回 OK
                        unsafe { CloseHandle(handle) }.ok();
                        Ok(())
                    }
                    Err(e) => {
                        // 连接失败，关闭句柄并返回降级错误
                        unsafe { CloseHandle(handle) }.ok();
                        bail!(
                            "NovaKit 管道连接超时（{}ms），降级为直接启动主程序",
                            PIPE_TIMEOUT_MS
                        );
                    }
                }
            }
            Err(_) => {
                // 管道不存在，直接降级
                bail!(
                    "NovaKit 管道未找到（{}ms），降级为直接启动主程序",
                    PIPE_TIMEOUT_MS
                );
            }
        }
    }

    #[cfg(not(windows))]
    {
        // 非 Windows 平台：直接降级
        bail!("NovaKit 管道未实现（M4 起接入）");
    }
}

/// 带超时的管道连接（仅 Windows）。
#[cfg(windows)]
fn connect_with_timeout(handle: HANDLE) -> Result<()> {
    use std::os::windows::io::{AsRawHandle, RawHandle};
    use windows::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE};
    use windows::Win32::System::Pipes::{ConnectNamedPipe, PIPE_WAIT};
    use windows::Win32::System::Threading::{
        CreateEventW, WaitForSingleObject, INFINITE, WAIT_OBJECT_0,
    };

    let raw_handle = unsafe { handle.AsRawHandle() };
    if raw_handle == INVALID_HANDLE_VALUE.0 as RawHandle {
        bail!("无效的管道句柄");
    }

    // 创建事件对象用于异步等待
    let event = unsafe { CreateEventW(None, false, false, windows::core::PCWSTR::from_str("")) };
    if event.is_err() {
        bail!("创建事件对象失败");
    }
    let event = event.unwrap();

    // 尝试连接（异步）
    // 注意：ConnectNamedPipe 在异步模式下会立即返回 false，然后通过 WaitForSingleObject 等待
    let connected = unsafe { ConnectNamedPipe(handle, std::ptr::null_mut()) };

    // 等待连接完成（带超时）
    let wait_result = unsafe { WaitForSingleObject(event, PIPE_TIMEOUT_MS as u32) };

    // 清理事件对象
    unsafe { CloseHandle(event) }.ok();

    if wait_result == WAIT_OBJECT_0 {
        Ok(())
    } else {
        bail!(
            "NovaKit 管道连接超时（{}ms），降级为直接启动主程序",
            PIPE_TIMEOUT_MS
        );
    }
}
