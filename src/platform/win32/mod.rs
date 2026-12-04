//! Win32 实现（唯一允许出现 `windows::Win32` 的目录，R-DES-02）。
//!
//! 已实现（M1）：desktop_embed / fullscreen / dpi。
//! 未实现（后置）：taskbar（M3）/ window_mgmt（M2、M4）/ window_track / hotkey /
//! touchpad / context_menu / icon / clipboard —— 按手册 §2.2 在对应阶段拆出。

pub mod activate;
pub mod audio;
pub mod autostart;
pub mod clipboard;
pub mod desktop_embed;
pub mod dialog;
pub mod dpi;
pub mod file_dialog;
pub mod foreground;
pub mod fullscreen;
pub mod hotkey;
pub mod icon;
pub mod launcher;
pub mod mission;
pub mod mutex;
pub mod novakit_pipe;
pub mod shellmenu;
pub mod snapwatch;
pub mod sysinfo;
pub mod taskbar;
pub mod window_mgmt;

use anyhow::Result;

use super::{
    Clipboard, Clock, DesktopLayer, DpiCtl, FileDialog, ForegroundWatch, FrontApp, FrontCallback,
    FullscreenCallback, FullscreenWatch, IconSource, Launcher, LocalClock, MenuEntry,
    PlatformError, SnapZone, SysInfo, SysSnapshot, SystemLevel, TaskbarCtl, WindowActivate,
    WindowHandle, WindowMgmt, WindowTrack,
};

fn not_yet<T>(what: &'static str) -> Result<T> {
    Err(PlatformError::Unsupported(what).into())
}

/// 把窗口嵌入桌面壁纸层（图标之下）。见手册 §2.3。
pub fn embed_to_desktop(hwnd: WindowHandle) -> Result<()> {
    desktop_embed::embed_to_desktop(hwnd)
}

pub fn reembed() -> Result<()> {
    desktop_embed::reembed()
}

pub fn taskbar_hide() -> Result<()> {
    taskbar::hide()
}

pub fn taskbar_show() -> Result<()> {
    taskbar::show()
}

pub fn taskbar_is_hidden() -> Result<bool> {
    taskbar::is_hidden()
}

pub fn snap(hwnd: WindowHandle, zone: SnapZone) -> Result<()> {
    window_mgmt::snap_zone(hwnd, zone)
}

pub fn tiles_apply(targets: &[WindowHandle], layout: &str, gap: i32) -> Result<usize> {
    window_mgmt::apply_tiles(targets, layout, gap)
}

pub fn move_resize(hwnd: WindowHandle, rect: crate::platform::snap_geom::Rect) -> Result<()> {
    window_mgmt::move_resize(hwnd, rect)
}

pub fn work_area(hwnd: WindowHandle) -> Result<crate::platform::snap_geom::Rect> {
    window_mgmt::work_area_of(hwnd)
}

pub fn cursor_zone(edge: i32) -> Result<Option<SnapZone>> {
    snapwatch::cursor_zone(edge)
}

/// 注册全局快捷键。返回成功注册的条数。
pub fn hotkeys_install(
    bindings: &[crate::platform::hotkey_map::Binding],
    dispatch: hotkey::Dispatch,
) -> Result<usize> {
    let mut specs = Vec::new();
    let mut id = 1;
    for b in bindings {
        let Some(vk) = crate::platform::hotkey_map::parse_vk(&b.key) else {
            tracing::warn!(key = %b.key, "无法解析的快捷键键名，跳过");
            continue;
        };
        specs.push(hotkey::HotkeySet {
            id,
            mods: b.mod_flags(),
            vk,
            action: b.action.clone(),
        });
        id += 1;
    }
    let n = specs.len();
    hotkey::spawn(specs, dispatch)?;
    Ok(n)
}

pub fn switch_desktop(dir: hotkey::DesktopDir) -> Result<()> {
    hotkey::switch_desktop(dir)
}

pub fn mission_list() -> Vec<mission::MissionItem> {
    mission::list()
}

pub fn mission_thumb(hwnd: WindowHandle, max_w: u32) -> Option<String> {
    mission::thumb(hwnd, max_w)
}

pub fn mission_activate(hwnd: WindowHandle) -> Result<()> {
    mission::activate(hwnd)
}

pub fn mission_minimize(hwnd: WindowHandle) -> Result<()> {
    mission::minimize(hwnd)
}

pub fn mission_close(hwnd: WindowHandle) -> Result<()> {
    mission::close(hwnd)
}

pub fn mission_foreground() -> Option<isize> {
    mission::foreground()
}

pub fn shellmenu_install(exe: &str) -> Result<()> {
    shellmenu::install(exe)
}

pub fn shellmenu_uninstall() -> Result<()> {
    shellmenu::uninstall()
}

pub fn shellmenu_installed() -> Option<String> {
    shellmenu::installed_exe()
}

pub fn minimize_to_dock(hwnd: WindowHandle) -> Result<()> {
    let _ = hwnd;
    not_yet("最小化到 Dock（M2 实现）")
}

pub fn is_fullscreen(hwnd: WindowHandle) -> Result<bool> {
    fullscreen::is_fullscreen(hwnd)
}

pub struct Win32;

impl DesktopLayer for Win32 {
    fn embed(&self, hwnd: WindowHandle) -> Result<()> {
        embed_to_desktop(hwnd)
    }
    fn reembed(&self) -> Result<()> {
        reembed()
    }
}

impl TaskbarCtl for Win32 {
    fn hide(&self) -> Result<()> {
        taskbar_hide()
    }
    fn show(&self) -> Result<()> {
        taskbar_show()
    }
    fn is_hidden(&self) -> Result<bool> {
        taskbar_is_hidden()
    }
    fn spawn_watchdog(&self, interval_ms: u64) {
        taskbar::spawn_watchdog(interval_ms)
    }
    fn stop_watchdog(&self) {
        taskbar::stop_watchdog()
    }
}

impl WindowMgmt for Win32 {
    fn snap(&self, hwnd: WindowHandle, zone: SnapZone) -> Result<()> {
        snap(hwnd, zone)
    }
    fn minimize_to_dock(&self, hwnd: WindowHandle) -> Result<()> {
        minimize_to_dock(hwnd)
    }
}

impl FullscreenWatch for Win32 {
    fn is_fullscreen(&self, hwnd: WindowHandle) -> Result<bool> {
        is_fullscreen(hwnd)
    }
    fn subscribe(&self, cb: FullscreenCallback) -> Result<()> {
        fullscreen::subscribe(cb)
    }
}

impl DpiCtl for Win32 {
    fn enable_per_monitor_v2(&self) -> Result<()> {
        dpi::enable_per_monitor_v2()
    }
    fn scale_of(&self, hwnd: WindowHandle) -> Result<f64> {
        dpi::scale_of(hwnd)
    }
}

impl Launcher for Win32 {
    fn launch(
        &self,
        path: &std::path::Path,
        args: Option<&str>,
        cwd: Option<&std::path::Path>,
    ) -> Result<()> {
        launcher::launch(path, args, cwd)
    }
}

impl WindowTrack for Win32 {
    fn running_executables(&self) -> Result<Vec<String>> {
        Ok(launcher::running_executables())
    }
    fn minimized_executables(&self) -> Result<Vec<String>> {
        Ok(launcher::minimized_executables())
    }
}

impl IconSource for Win32 {
    fn extract_rgba(&self, path: &std::path::Path, size: u32) -> Result<image::RgbaImage> {
        icon::extract_rgba(path, size)
    }
}

impl WindowActivate for Win32 {
    fn toggle(&self, path: &str) -> Result<String> {
        Ok(activate::toggle(path)?.as_str().to_string())
    }
    fn hide(&self, path: &str) -> Result<usize> {
        activate::hide(path)
    }
    fn show(&self, path: &str) -> Result<usize> {
        activate::show(path)
    }
}

impl ForegroundWatch for Win32 {
    fn current(&self) -> FrontApp {
        foreground::current()
    }
    fn menus(&self) -> Vec<MenuEntry> {
        foreground::foreground_menus()
    }
    fn subscribe(&self, cb: FrontCallback) -> Result<()> {
        foreground::subscribe(cb)
    }
}

impl SysInfo for Win32 {
    fn snapshot(&self) -> Result<SysSnapshot> {
        sysinfo::snapshot()
    }
}

impl Clipboard for Win32 {
    fn copy_files(&self, paths: &[std::path::PathBuf]) -> Result<()> {
        clipboard::copy_files(paths)
    }
}

impl SystemLevel for Win32 {
    fn volume(&self) -> Option<(f32, bool)> {
        audio::volume_state()
    }
    fn brightness(&self) -> Option<u32> {
        audio::brightness_state()
    }
}

impl Clock for Win32 {
    fn now(&self) -> LocalClock {
        sysinfo::now()
    }
}

impl FileDialog for Win32 {
    fn pick_image(&self, title: &str) -> Result<Option<std::path::PathBuf>> {
        file_dialog::pick_image(title)
    }

    fn pick_file(
        &self,
        title: &str,
        filters: &[(&str, &str)],
    ) -> Result<Option<std::path::PathBuf>> {
        file_dialog::pick_file(title, filters)
    }
}

static INSTANCE: Win32 = Win32;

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

/// NovaKit 管道连接（§6.14）。
pub fn novakit_pipe_try_connect() -> anyhow::Result<()> {
    novakit_pipe::try_connect_pipe()
}

/// 进程是否存活（`STILL_ACTIVE == 259`）。
pub fn pid_alive(pid: u32) -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    const STILL_ACTIVE: u32 = 259;
    // SAFETY: 句柄在成功路径上关闭；只做查询，不修改目标进程。
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return false;
        };
        let mut code = 0u32;
        let ok = GetExitCodeProcess(h, &mut code).is_ok();
        let _ = CloseHandle(h);
        ok && code == STILL_ACTIVE
    }
}

/// 删除 `HKCU\Software\<name>` 整棵子树；键不存在返回 Ok。
pub fn registry_purge_key(name: &str) -> anyhow::Result<()> {
    use windows::core::PCWSTR;
    use windows::Win32::System::Registry::{RegDeleteTreeW, HKEY_CURRENT_USER};
    let path = format!(r"Software\{name}");
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    // SAFETY: 只删 HKCU 下一个已知键；p 以 NUL 结尾。
    let rc = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(wide.as_ptr())) };
    if rc.0 == 0 || rc.0 == 2 {
        Ok(())
    } else {
        anyhow::bail!("RegDeleteTreeW({path}) 失败：{}", rc.0)
    }
}

/// §6.9：系统是否报告「有全屏独占应用在跑」。
///
/// `SHQueryUserNotificationState` 是 Windows 自己维护的状态机，
/// 游戏/演示/全屏视频都会让它返回非 `QUNS_ACCEPTS_NOTIFICATIONS`。
/// 只认 D3D 全屏与演示模式两个值：`QUNS_BUSY` 在普通全屏浏览器视频下
/// 也会出现，拿它当判据会把看视频误判成打游戏。
pub fn game_fullscreen() -> bool {
    use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    // SAFETY: 只写栈上的枚举值；失败按「没有」处理。
    unsafe {
        let mut state = windows::Win32::UI::Shell::QUERY_USER_NOTIFICATION_STATE::default();
        if SHQueryUserNotificationState(&mut state).is_err() {
            return false;
        }
        state == QUNS_RUNNING_D3D_FULL_SCREEN
    }
}
