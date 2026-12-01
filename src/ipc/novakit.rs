//! NovaKit 联动（D-08 / R-DES-18）：只走命名管道，不直接操作 NovaKit 的文件。
//!
//! 管道名：`\\.\pipe\novakit-ipc`；协议 JSON Lines。
//! 管道不存在时优雅降级：Dock 图标点击直接启动 NovaKit 主程序。

use anyhow::Result;
use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\novakit-ipc";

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

pub fn ping() -> Result<()> {
    anyhow::bail!("NovaKit 管道未实现（M4 起接入）")
}
