//! 单实例锁 + 主进程存活标记。
//!
//! 两件事：
//! 1. 单实例：主路径用 tauri-plugin-single-instance（第二次启动时聚焦已开窗口）；
//! 2. **存活标记**（§6.10）：创建 `Global\DesopMainRunning` 命名互斥体，
//!    守护进程靠它判断主进程在不在。句柄必须持有到进程结束。

/// 创建主进程互斥体。是非 Windows 平台时为空操作。
pub fn acquire() -> anyhow::Result<()> {
    crate::platform::create_main_mutex()
}
