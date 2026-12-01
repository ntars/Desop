//! 平台抽象层（R-DES-03）。
//!
//! 业务代码只依赖本模块的 trait 与类型，禁止直接引用 `windows::Win32`。
//! Windows 实现在 `platform::win32`；其它平台在 `platform::stub`，返回 `Unsupported`。

use anyhow::Result;

pub mod fullscreen_geom;
pub mod hotkey_map;
pub mod snap_geom;
pub mod stub;
pub mod tiles;
#[cfg(windows)]
pub mod win32;
pub mod window_filter;

#[cfg(windows)]
pub use win32::clipboard::{
    ignore_marked as clipboard_ignore_marked, read_text as read_clipboard_text,
    sequence as clipboard_sequence,
};
#[cfg(windows)]
pub use win32::game_fullscreen;

#[cfg(windows)]
pub fn write_clipboard_text(text: &str) -> Result<()> {
    win32::clipboard::write_text(text)
}

#[cfg(not(windows))]
pub fn read_clipboard_text() -> Option<String> {
    None
}

#[cfg(not(windows))]
pub fn clipboard_ignore_marked() -> bool {
    false
}

#[cfg(not(windows))]
pub fn clipboard_sequence() -> u32 {
    0
}

#[cfg(not(windows))]
pub fn write_clipboard_text(_text: &str) -> Result<()> {
    Ok(())
}
/// 主进程存活互斥体（§6.10）。句柄由主进程持有到退出，守护用它判断存活。
#[cfg(windows)]
pub use win32::mutex::{create_main_mutex, main_mutex_exists};

#[cfg(not(windows))]
pub fn game_fullscreen() -> bool {
    false
}

#[cfg(not(windows))]
pub fn create_main_mutex() -> Result<()> {
    Ok(())
}

#[cfg(not(windows))]
pub fn main_mutex_exists() -> bool {
    false
}

/// 平台窗口句柄。Windows 上即 HWND，其它平台为不透明整数。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowHandle(pub isize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapZone {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// 壁纸窗口嵌入桌面层（D-04）。
pub trait DesktopLayer: Send + Sync {
    fn embed(&self, hwnd: WindowHandle) -> Result<()>;
    /// Explorer 重启后重新嵌入（TaskbarCreated）。
    fn reembed(&self) -> Result<()>;
}

/// 原任务栏显示/隐藏（D-19）。
pub trait TaskbarCtl: Send + Sync {
    fn hide(&self) -> Result<()>;
    fn show(&self) -> Result<()>;
    fn is_hidden(&self) -> Result<bool>;
    /// T-M3-07：启动「任务栏被恢复则重新隐藏」的轮询看门狗。
    ///
    /// 只在用户显式开启隐藏任务栏后调用；调用方负责一次性语义
    /// （重复调用会起多个轮询线程，见 `parts::menubar::ensure_taskbar_watchdog`）。
    /// stub 平台上是空实现，不产生线程。
    fn spawn_watchdog(&self, interval_ms: u64);
    /// 停止看门狗（用户关掉「隐藏任务栏」时调用）。
    fn stop_watchdog(&self);
}

/// 窗口吸附与最小化到 Dock（D-23）。
pub trait WindowMgmt: Send + Sync {
    fn snap(&self, hwnd: WindowHandle, zone: SnapZone) -> Result<()>;
    fn minimize_to_dock(&self, hwnd: WindowHandle) -> Result<()>;
}

/// 全屏回调：参数为「当前是否处于全屏」。
pub type FullscreenCallback = Box<dyn Fn(bool) + Send + Sync>;

/// 全屏检测（D-26 / R-DES-12）：事件 + 矩形比对双路。
pub trait FullscreenWatch: Send + Sync {
    /// 单次查询：比对窗口矩形与所在显示器矩形（双路中的「矩形比对」）。
    fn is_fullscreen(&self, hwnd: WindowHandle) -> Result<bool>;
    /// 订阅变化（双路中的「事件」：SetWinEventHook + WM_DISPLAYCHANGE）。
    fn subscribe(&self, cb: FullscreenCallback) -> Result<()>;
}

/// DPI 感知（R-DES-21 / T-M1-07）。
pub trait DpiCtl: Send + Sync {
    /// 进程级 Per-Monitor V2；必须在创建任何窗口之前调用。
    fn enable_per_monitor_v2(&self) -> Result<()>;
    /// 窗口所在显示器的缩放比例（1.0 = 96 DPI）。
    fn scale_of(&self, hwnd: WindowHandle) -> Result<f64>;
}

/// 启动外部程序（T-M2-05）。Windows 用 `ShellExecuteW`，能吃 .lnk/文件夹/URL。
pub trait Launcher: Send + Sync {
    fn launch(
        &self,
        path: &std::path::Path,
        args: Option<&str>,
        cwd: Option<&std::path::Path>,
    ) -> Result<()>;
}

/// 运行状态检测（T-M2-06）：返回「有可见窗口的进程」可执行文件全路径。
pub trait WindowTrack: Send + Sync {
    fn running_executables(&self) -> Result<Vec<String>>;
    /// 处于最小化状态的窗口所属可执行文件（同一程序多窗口会重复出现，用于计数）。
    fn minimized_executables(&self) -> Result<Vec<String>>;
}

/// 四态点击（T-M2-07）：返回 `not_running` / `restored` / `minimized` / `foregrounded`。
pub trait WindowActivate: Send + Sync {
    fn toggle(&self, path: &str) -> Result<String>;
    /// 隐藏到 Dock（T-M2-14 降级方案）：返回被隐藏的窗口数。
    fn hide(&self, path: &str) -> Result<usize>;
    /// 从 Dock 恢复：返回被恢复的窗口数。
    fn show(&self, path: &str) -> Result<usize>;
}

/// 系统文件选择框（T-M2-09）。Windows 用 `GetOpenFileNameW`。
///
/// 不能用前端 `<input type="file">`：WebView2 只给假路径，拿不到真实文件。
pub trait FileDialog: Send + Sync {
    fn pick_image(&self, title: &str) -> Result<Option<std::path::PathBuf>>;
    /// 通用文件选择（T-M5-02..07 的入口）。默认实现退回 `pick_image`，
    /// 这样新增平台不必立刻实现，也不会把壁纸选图退化成「只能选图片」。
    fn pick_file(
        &self,
        title: &str,
        filters: &[(&str, &str)],
    ) -> Result<Option<std::path::PathBuf>> {
        let _ = filters;
        self.pick_image(title)
    }
}

/// 前台应用快照（T-M3-02）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FrontApp {
    /// 进程可执行文件名，如 `notepad.exe`；用于图标与标题兜底。
    pub process: String,
    /// 窗口标题；某些应用（UWP）为空。
    pub title: String,
    /// 窗口句柄数值。
    pub hwnd: isize,
}

/// 前台窗口菜单项（T-M3-03）。`children` 为下拉子菜单。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuEntry {
    pub label: String,
    pub enabled: bool,
    pub id: u32,
    pub children: Option<Vec<MenuEntry>>,
}

pub type FrontCallback = Box<dyn Fn(&FrontApp) + Send + Sync>;

/// 前台跟踪 + 菜单读取（T-M3-02、T-M3-03）。
pub trait ForegroundWatch: Send + Sync {
    fn current(&self) -> FrontApp;
    fn menus(&self) -> Vec<MenuEntry>;
    fn subscribe(&self, cb: FrontCallback) -> Result<()>;
}

/// CPU / 内存 / 磁盘 / 电池 / 音量 / 网络 / 输入法 的一次快照（T-M3-04、T-M3-13）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SysSnapshot {
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub mem_used_mb: u64,
    pub mem_total_mb: u64,
    pub disk_percent: f32,
    pub disk_free_gb: f32,
    pub disk_total_gb: f32,
    /// `None` = 无电池（台式机）；`Some(-1)` = 正在充电且未上报百分比。
    pub battery_percent: Option<i32>,
    pub battery_charging: bool,
    pub volume_percent: u8,
    pub volume_muted: bool,
    pub online: bool,
    /// 蓝牙无线电是否开着（`bthserv` 在跑）。台式机无蓝牙时恒 `false`。
    pub bluetooth_on: bool,
    /// 专注助手 / 勿扰是否开启。
    pub dnd_on: bool,
    /// 输入法/键盘布局的本地化名称，如 `中文(简体，中国)`。
    pub input_method: String,
}

/// 系统监控数据采集（T-M3-04、T-M3-13）。
pub trait SysInfo: Send + Sync {
    fn snapshot(&self) -> Result<SysSnapshot>;
}

/// 本地时间快照（T-M3-04 时间状态项）。
///
/// 单独一个 trait 而不是塞进 `SysSnapshot`：时间每秒变，系统指标 1–2s 采一次，
/// 合并会导致每秒都去查 CPU 负载。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LocalClock {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    /// 0 = 周日，6 = 周六（与 `SYSTEMTIME.wDayOfWeek` 一致）。
    pub weekday: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// 本地时间（T-M3-04）。
pub trait Clock: Send + Sync {
    fn now(&self) -> LocalClock;
}

/// 剪贴板文件写入（T-M4-06 批量拖出）。
///
/// 真正的拖放需要实现 `IDataObject` + `DoDragDrop` 模态循环；先提供 `CF_HDROP`
/// 写入，用户在资源管理器里 Ctrl+V 即可，覆盖面更广。
pub trait Clipboard: Send + Sync {
    fn copy_files(&self, paths: &[std::path::PathBuf]) -> Result<()>;
}

/// 音量与屏幕亮度采集（T-M4-04 系统事件项）。
///
/// 两个都返回 `Option`：静音设备、无亮度控制的台机、精简驱动都属正常情况，
/// 拿不到就返回 `None`，前端隐藏对应条目即可，不该报错。
pub trait SystemLevel: Send + Sync {
    /// (主音量 0.0–1.0, 是否静音)
    fn volume(&self) -> Option<(f32, bool)>;
    /// 主屏亮度 0–100
    fn brightness(&self) -> Option<u32>;
}

/// 图标提取（T-M2-02）。
pub trait IconSource: Send + Sync {
    fn extract_rgba(&self, path: &std::path::Path, size: u32) -> Result<image::RgbaImage>;
}

#[derive(Debug, thiserror::Error)]
pub enum PlatformError {
    #[error("当前平台不支持该能力：{0}")]
    Unsupported(&'static str),
    #[error("{0}")]
    Other(String),
}

#[cfg(not(windows))]
pub use stub as imp;
#[cfg(windows)]
pub use win32 as imp;

pub fn desktop_layer() -> &'static dyn DesktopLayer {
    imp::desktop_layer()
}

pub fn taskbar() -> &'static dyn TaskbarCtl {
    imp::taskbar()
}

pub fn window_mgmt() -> &'static dyn WindowMgmt {
    imp::window_mgmt()
}

pub fn fullscreen_watch() -> &'static dyn FullscreenWatch {
    imp::fullscreen_watch()
}

pub fn dpi() -> &'static dyn DpiCtl {
    imp::dpi()
}

pub fn launcher() -> &'static dyn Launcher {
    imp::launcher()
}

pub fn window_track() -> &'static dyn WindowTrack {
    imp::window_track()
}

pub fn icon_source() -> &'static dyn IconSource {
    imp::icon_source()
}

pub fn window_activate() -> &'static dyn WindowActivate {
    imp::window_activate()
}

pub fn file_dialog() -> &'static dyn FileDialog {
    imp::file_dialog()
}

pub fn foreground() -> &'static dyn ForegroundWatch {
    imp::foreground()
}

pub fn sysinfo() -> &'static dyn SysInfo {
    imp::sysinfo()
}

pub fn clock() -> &'static dyn Clock {
    imp::clock()
}

pub fn system_level() -> &'static dyn SystemLevel {
    imp::system_level()
}

pub fn clipboard() -> &'static dyn Clipboard {
    imp::clipboard()
}

/// 启动前的前置检查（纯逻辑，便于在非 Windows 上测试）。
///
/// `.lnk`/`.exe` 必须先存在；`shell:AppsFolder` 这类 shell 协议与 `https://` URL
/// 交给 ShellExecuteW 自己解析，不做本地路径检查。
pub fn launch_precheck(path: &str, exists: bool) -> bool {
    exists || path.contains("://") || path.starts_with("shell:")
}

#[cfg(test)]
mod launch_tests {
    use super::launch_precheck;

    #[test]
    fn launch_precheck_allows_shell_and_url() {
        assert!(launch_precheck("shell:AppsFolder", false));
        assert!(launch_precheck("https://example.com", false));
        assert!(launch_precheck(r"C:\Windows\notepad.exe", true));
        assert!(!launch_precheck(r"C:\nope\missing.exe", false));
    }
}

// ───────────────────── M4：窗口管理 / 会话 / 右键菜单门面 ─────────────────────

use serde::Serialize;

/// 调度中心里的一行窗口（平台无关视图）。
#[derive(Debug, Clone, Serialize)]
pub struct MissionItemView {
    pub hwnd: isize,
    pub title: String,
    pub pid: u32,
    pub exe: String,
    pub exe_name: String,
    pub minimized: bool,
    pub icon: Option<String>,
}

/// 把窗口吸附到 `zone`。
pub fn snap_zone(hwnd: WindowHandle, zone: SnapZone) -> Result<()> {
    #[cfg(windows)]
    {
        win32::snap(hwnd, zone)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, zone);
        Err(PlatformError::Unsupported("窗口吸附").into())
    }
}

/// 把窗口移到任意矩形（卡片拖到格子上）。
pub fn snap_free(hwnd: WindowHandle, rect: snap_geom::Rect) -> Result<()> {
    #[cfg(windows)]
    {
        win32::move_resize(hwnd, rect)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, rect);
        Err(PlatformError::Unsupported("移动窗口").into())
    }
}

/// 按预设布局摆放一组窗口，返回实际摆放数量。
pub fn tiles_apply(targets: &[WindowHandle], layout: &str, gap: i32) -> Result<usize> {
    #[cfg(windows)]
    {
        win32::tiles_apply(targets, layout, gap)
    }
    #[cfg(not(windows))]
    {
        let _ = (targets, layout, gap);
        Err(PlatformError::Unsupported("磁贴布局").into())
    }
}

/// 窗口所在显示器的工作区。
pub fn work_area(hwnd: WindowHandle) -> Result<snap_geom::Rect> {
    #[cfg(windows)]
    {
        win32::work_area(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Err(PlatformError::Unsupported("工作区查询").into())
    }
}

/// 光标当前落在哪个吸附区。
pub fn cursor_zone(edge: i32) -> Result<Option<SnapZone>> {
    #[cfg(windows)]
    {
        win32::cursor_zone(edge)
    }
    #[cfg(not(windows))]
    {
        let _ = edge;
        Ok(None)
    }
}

/// 订阅「拖动结束 → 自动吸附」。
pub fn snap_watch_subscribe() -> Result<()> {
    #[cfg(windows)]
    {
        win32::snapwatch::subscribe()
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

/// 注册全局快捷键，返回注册条数。
pub fn hotkeys_install(
    bindings: &[hotkey_map::Binding],
    dispatch: hotkey_map::Dispatch,
) -> Result<usize> {
    #[cfg(windows)]
    {
        win32::hotkeys_install(bindings, dispatch)
    }
    #[cfg(not(windows))]
    {
        let _ = (bindings, dispatch);
        Ok(0)
    }
}

/// 切换虚拟桌面（Win+Ctrl+←/→ 模拟）。
pub fn desktop_switch(prev: bool) -> Result<()> {
    #[cfg(windows)]
    {
        win32::switch_desktop(if prev {
            win32::hotkey::DesktopDir::Prev
        } else {
            win32::hotkey::DesktopDir::Next
        })
    }
    #[cfg(not(windows))]
    {
        let _ = prev;
        Err(PlatformError::Unsupported("切换虚拟桌面").into())
    }
}

pub fn mission_list() -> Vec<MissionItemView> {
    #[cfg(windows)]
    {
        win32::mission_list()
            .into_iter()
            .map(|m| MissionItemView {
                hwnd: m.hwnd,
                exe_name: m
                    .exe
                    .rsplit(['\\', '/'])
                    .next()
                    .unwrap_or_default()
                    .to_string(),
                title: m.title,
                pid: m.pid,
                exe: m.exe,
                minimized: m.minimized,
                icon: m.icon,
            })
            .collect()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

pub fn mission_thumb(hwnd: WindowHandle, max_w: u32) -> Option<String> {
    #[cfg(windows)]
    {
        win32::mission_thumb(hwnd, max_w)
    }
    #[cfg(not(windows))]
    {
        let _ = (hwnd, max_w);
        None
    }
}

pub fn mission_activate(hwnd: WindowHandle) -> Result<()> {
    #[cfg(windows)]
    {
        win32::mission_activate(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Err(PlatformError::Unsupported("激活窗口").into())
    }
}

pub fn mission_minimize(hwnd: WindowHandle) -> Result<()> {
    #[cfg(windows)]
    {
        win32::mission_minimize(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Ok(())
    }
}

pub fn mission_close(hwnd: WindowHandle) -> Result<()> {
    #[cfg(windows)]
    {
        win32::mission_close(hwnd)
    }
    #[cfg(not(windows))]
    {
        let _ = hwnd;
        Ok(())
    }
}

pub fn mission_foreground() -> Option<isize> {
    #[cfg(windows)]
    {
        win32::mission_foreground()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// 安装「用 Desop 打开」右键菜单。
pub fn shellmenu_install(exe: &str) -> Result<()> {
    #[cfg(windows)]
    {
        win32::shellmenu_install(exe)
    }
    #[cfg(not(windows))]
    {
        let _ = exe;
        Err(PlatformError::Unsupported("右键菜单扩展").into())
    }
}

pub fn shellmenu_uninstall() -> Result<()> {
    #[cfg(windows)]
    {
        win32::shellmenu_uninstall()
    }
    #[cfg(not(windows))]
    {
        Ok(())
    }
}

pub fn shellmenu_installed() -> Option<String> {
    #[cfg(windows)]
    {
        win32::shellmenu_installed()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// 通用文件选择（T-M6-07 导入快照用）。
///
/// `filters` 是 `[["名称", "*.json;*.txt"], ...]` 的形式，空数组表示「全部文件」。
#[tauri::command]
pub fn file_pick(title: String, filters: Vec<(String, String)>) -> Option<String> {
    let owned: Vec<(String, String)> = if filters.is_empty() {
        vec![("全部".into(), "*.*".into())]
    } else {
        filters
    };
    let refs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .collect();
    file_dialog()
        .pick_file(&title, &refs)
        .ok()
        .flatten()
        .map(|p| p.to_string_lossy().to_string())
}

// ───────────── 自启（T-M7-03） ─────────────

/// 三种自启方式互斥设置。返回设置后实际生效的项（诊断用）。
pub fn autostart_apply(mode: &str, exe: &str) -> anyhow::Result<Vec<String>> {
    #[cfg(windows)]
    {
        win32::autostart::apply(mode, exe)
    }
    #[cfg(not(windows))]
    {
        let _ = (mode, exe);
        anyhow::bail!("自启只在 Windows 上可用")
    }
}

/// 当前实际生效的自启项（可能因为历史遗留出现多项）。
pub fn autostart_state() -> Vec<String> {
    #[cfg(windows)]
    {
        win32::autostart::state()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// 当前进程的 exe 完整路径（绿色版移动后要重装自启项）。
pub fn current_exe() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

// ───────────── 进程存活 / 注册表根键清理（T-M7-04 / T-M7-06） ─────────────

/// 进程是否还活着（守护进程用）。Windows 走 `OpenProcess`，其它平台 `kill -0`。
pub fn pid_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        win32::pid_alive(pid)
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
}

/// 删掉 `HKCU\Software\<name>` 整棵子树（卸载清理用）。键不存在视为成功。
pub fn registry_purge_key(name: &str) -> anyhow::Result<()> {
    #[cfg(windows)]
    {
        win32::registry_purge_key(name)
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Ok(())
    }
}
