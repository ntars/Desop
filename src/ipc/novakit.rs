//! NovaKit 联动（D-08 / R-DES-18）：只走命名管道，不直接操作 NovaKit 的文件。
//!
//! 管道名：`\\.\pipe\novakit-ipc`；协议 JSON Lines。
//! 管道不存在时优雅降级：Dock 图标点击直接启动 NovaKit 主程序。
//!
//! 超时策略（§6.14）：管道连接/读写统一使用 500ms 超时，避免阻塞主线程。
//! 降级语义：管道不可用时（不存在/连接失败/超时），调用 `NovaKit.exe` 主程序。
//!
//! Win32 管道调用已下沉到 `platform::win32::novakit_pipe`（R-DES-03）。

use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};

/// 管道名（协议常量，跨平台一致）。
pub const PIPE_NAME: &str = r"\\.\pipe\novakit-ipc";

/// 管道连接超时（毫秒，协议常量）。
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
        crate::platform::win32::novakit_pipe_try_connect()
    }

    #[cfg(not(windows))]
    {
        // 非 Windows 平台：直接降级
        bail!("NovaKit 管道未实现（M4 起接入）")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_new_starts_at_id_1() {
        let client = NovaKitClient::new();
        assert_eq!(client.next_id, 1);
    }

    #[test]
    fn next_request_increments_id() {
        let mut client = NovaKitClient::new();

        let r1 = client.next_request("dock:state", serde_json::json!({}));
        assert_eq!(r1.id, 1);
        assert_eq!(r1.method, "dock:state");

        let r2 = client.next_request("wp_set", serde_json::json!({"url": "file:///a.png"}));
        assert_eq!(r2.id, 2);
        assert_eq!(r2.method, "wp_set");

        // third request gets id 3
        let r3 = client.next_request("wp_clear", serde_json::json!({}));
        assert_eq!(r3.id, 3);
    }

    #[test]
    fn is_available_returns_false_on_non_windows() {
        let client = NovaKitClient::new();
        assert!(!client.is_available());
    }

    #[test]
    fn default_client_is_same_as_new() {
        let c1 = NovaKitClient::new();
        let c2: NovaKitClient = Default::default();
        assert_eq!(c1.next_id, c2.next_id);
    }

    #[test]
    fn pipe_name_is_correct() {
        assert_eq!(PIPE_NAME, r"\\.\pipe\novakit-ipc");
    }

    #[test]
    fn pipe_timeout_is_500ms() {
        assert_eq!(PIPE_TIMEOUT_MS, 500);
    }

    #[test]
    fn request_serializes_correctly() {
        let mut client = NovaKitClient::new();
        let req = client.next_request("test_method", serde_json::json!({"key": "value"}));
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains(r#""id":1"#));
        assert!(json.contains(r#""method":"test_method""#));
    }

    #[test]
    fn response_deserializes_ok() {
        let json = r#"{"id":42,"ok":true}"#;
        let resp: Response = serde_json::from_str(json).unwrap();
        assert_eq!(resp.id, 42);
        assert!(resp.ok);
        assert!(resp.error.is_none());

        let json_err = r#"{"id":1,"ok":false,"error":"pipe not found"}"#;
        let resp: Response = serde_json::from_str(json_err).unwrap();
        assert!(!resp.ok);
        assert_eq!(resp.error, Some("pipe not found".to_string()));
    }

    #[test]
    fn tool_info_serializes() {
        let info = ToolInfo {
            id: "dock".to_string(),
            name: "Dock 控制".to_string(),
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains(r#""id":"dock""#));
        assert!(json.contains(r#""name":"Dock 控制""#));
    }

    #[test]
    fn ping_fails_on_non_windows() {
        let result = ping();
        assert!(result.is_err());
        let err = result.unwrap_err().to_string();
        assert!(err.contains("NovaKit 管道未实现"));
    }
}
