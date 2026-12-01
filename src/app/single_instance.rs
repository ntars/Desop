//! 单实例锁。主路径用 tauri-plugin-single-instance；
//! 该文件保留自建命名互斥体的降级实现位（T-M0-04 失败回退）。

/// Windows 上为 `CreateMutexW("Global\\DesopSingleInstance")`，
/// 其它平台暂不支持（由插件承担）。
pub fn acquire() -> anyhow::Result<()> {
    Ok(())
}
