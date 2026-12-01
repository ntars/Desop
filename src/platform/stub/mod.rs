//! 非 Windows 平台的空实现（编译期存在，运行期返回 Unsupported）。

use anyhow::Result;

use super::{
    Clipboard, Clock, DesktopLayer, DpiCtl, FileDialog, ForegroundWatch, FrontApp, FrontCallback,
    FullscreenCallback, FullscreenWatch, IconSource, Launcher, LocalClock, MenuEntry,
    PlatformError, SnapZone, SysInfo, SysSnapshot, SystemLevel, TaskbarCtl, WindowActivate,
    WindowHandle, WindowMgmt, WindowTrack,
};

pub struct Stub;

fn unsupported<T>(what: &'static str) -> Result<T> {
    Err(PlatformError::Unsupported(what).into())
}

impl DesktopLayer for Stub {
    fn embed(&self, _hwnd: WindowHandle) -> Result<()> {
        unsupported("桌面层嵌入")
    }
    fn reembed(&self) -> Result<()> {
        unsupported("桌面层重嵌")
    }
}

impl TaskbarCtl for Stub {
    fn hide(&self) -> Result<()> {
        unsupported("隐藏任务栏")
    }
    fn show(&self) -> Result<()> {
        unsupported("显示任务栏")
    }
    fn is_hidden(&self) -> Result<bool> {
        unsupported("查询任务栏状态")
    }
    fn spawn_watchdog(&self, _interval_ms: u64) {
        // 非 Windows 平台没有任务栏可守护，故意空实现。
    }
    fn stop_watchdog(&self) {}
}

impl WindowMgmt for Stub {
    fn snap(&self, _hwnd: WindowHandle, _zone: SnapZone) -> Result<()> {
        unsupported("窗口吸附")
    }
    fn minimize_to_dock(&self, _hwnd: WindowHandle) -> Result<()> {
        unsupported("最小化到 Dock")
    }
}

impl FullscreenWatch for Stub {
    fn is_fullscreen(&self, _hwnd: WindowHandle) -> Result<bool> {
        unsupported("全屏检测")
    }
    fn subscribe(&self, _cb: FullscreenCallback) -> Result<()> {
        unsupported("全屏事件订阅")
    }
}

impl DpiCtl for Stub {
    fn enable_per_monitor_v2(&self) -> Result<()> {
        Ok(()) // 非 Windows 平台由系统负责，无需设置
    }
    fn scale_of(&self, _hwnd: WindowHandle) -> Result<f64> {
        Ok(1.0)
    }
}

impl Launcher for Stub {
    fn launch(
        &self,
        _path: &std::path::Path,
        _args: Option<&str>,
        _cwd: Option<&std::path::Path>,
    ) -> Result<()> {
        unsupported("启动外部程序")
    }
}

impl WindowTrack for Stub {
    fn running_executables(&self) -> Result<Vec<String>> {
        // 非 Windows 平台没有 Win32 窗口概念，返回空表比报错更有用：
        // 前端仍能渲染 Dock，只是永远不显示运行指示。
        Ok(Vec::new())
    }
    fn minimized_executables(&self) -> Result<Vec<String>> {
        Ok(Vec::new())
    }
}

impl WindowActivate for Stub {
    fn toggle(&self, _path: &str) -> Result<String> {
        // 非 Windows 平台没有窗口可切换，等价于「未运行」
        Ok("not_running".into())
    }
    fn hide(&self, _path: &str) -> Result<usize> {
        Ok(0)
    }
    fn show(&self, _path: &str) -> Result<usize> {
        Ok(0)
    }
}

impl ForegroundWatch for Stub {
    fn current(&self) -> FrontApp {
        FrontApp::default()
    }
    fn menus(&self) -> Vec<MenuEntry> {
        Vec::new()
    }
    fn subscribe(&self, _cb: FrontCallback) -> Result<()> {
        Ok(())
    }
}

impl SysInfo for Stub {
    fn snapshot(&self) -> Result<SysSnapshot> {
        Ok(SysSnapshot::default())
    }
}

impl Clipboard for Stub {
    fn copy_files(&self, _paths: &[std::path::PathBuf]) -> Result<()> {
        unsupported("剪贴板文件写入")
    }
}

impl SystemLevel for Stub {
    fn volume(&self) -> Option<(f32, bool)> {
        None
    }
    fn brightness(&self) -> Option<u32> {
        None
    }
}

impl Clock for Stub {
    /// 非 Windows 平台只做开发预览：给 UTC 时间，格式与真机一致。
    fn now(&self) -> LocalClock {
        let secs = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let day = secs / 86_400;
        let rem = secs % 86_400;
        // 1970-01-01 是周四（weekday = 4）
        LocalClock {
            year: 1970 + (day / 365) as u16,
            month: 1,
            day: 1 + (day % 28) as u8,
            weekday: ((day + 4) % 7) as u8,
            hour: (rem / 3600) as u8,
            minute: ((rem % 3600) / 60) as u8,
            second: (rem % 60) as u8,
        }
    }
}

impl FileDialog for Stub {
    fn pick_image(&self, _title: &str) -> Result<Option<std::path::PathBuf>> {
        unsupported("文件选择框")
    }
}

impl IconSource for Stub {
    fn extract_rgba(&self, _path: &std::path::Path, _size: u32) -> Result<image::RgbaImage> {
        unsupported("图标提取")
    }
}

static INSTANCE: Stub = Stub;

pub fn desktop_layer() -> &'static dyn DesktopLayer {
    &INSTANCE
}
pub fn taskbar() -> &'static dyn TaskbarCtl {
    &INSTANCE
}
pub fn window_mgmt() -> &'static dyn WindowMgmt {
    &INSTANCE
}
pub fn fullscreen_watch() -> &'static dyn FullscreenWatch {
    &INSTANCE
}
pub fn dpi() -> &'static dyn DpiCtl {
    &INSTANCE
}
pub fn launcher() -> &'static dyn Launcher {
    &INSTANCE
}
pub fn window_track() -> &'static dyn WindowTrack {
    &INSTANCE
}
pub fn icon_source() -> &'static dyn IconSource {
    &INSTANCE
}
pub fn window_activate() -> &'static dyn WindowActivate {
    &INSTANCE
}
pub fn file_dialog() -> &'static dyn FileDialog {
    &INSTANCE
}
pub fn foreground() -> &'static dyn ForegroundWatch {
    &INSTANCE
}
pub fn sysinfo() -> &'static dyn SysInfo {
    &INSTANCE
}
pub fn clock() -> &'static dyn Clock {
    &INSTANCE
}
pub fn system_level() -> &'static dyn SystemLevel {
    &INSTANCE
}
pub fn clipboard() -> &'static dyn Clipboard {
    &INSTANCE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stub_reports_unsupported() {
        let e = desktop_layer().embed(WindowHandle(0)).unwrap_err();
        assert!(e.to_string().contains("不支持"));
    }
}
