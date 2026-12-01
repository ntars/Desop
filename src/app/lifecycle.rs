//! 启动 / 退出 / 重启。

use tauri::AppHandle;

/// Tauri `setup` 回调。**任何窗口创建之前**的进程级设置放这里最上面。
pub fn on_startup(app: &AppHandle) -> anyhow::Result<()> {
    tracing::info!("Desop starting, version {}", env!("CARGO_PKG_VERSION"));

    // 配置读写需要 AppHandle（路径解析），装到全局后纯逻辑代码可直接调用。
    crate::app::config::install_handle(app);

    // T-M1-07：重建/新建窗口前必须已开启 Per-Monitor V2（否则 150% 下模糊）。
    #[cfg(windows)]
    crate::platform::dpi().enable_per_monitor_v2()?;

    // T-M1-02 / T-M1-03：按层从底到顶创建窗口，壁纸层立刻嵌入桌面。
    crate::app::orchestrator::orchestrator().spawn_all(app)?;

    // T-M4-07/08：托盘是隐藏任务栏后唯一的主控入口，必须在窗口之后立刻装上。
    if let Err(e) = crate::app::tray_ui::install(app) {
        tracing::warn!(error = %e, "托盘图标创建失败（灵动岛与 Dock 仍可用）");
    }

    #[cfg(windows)]
    start_services(app);

    Ok(())
}

/// Windows 上的常驻服务：前台事件推送 + 任务栏接管（T-M3-02 / T-M3-06 / T-M3-07）。
#[cfg(windows)]
fn start_services(app: &AppHandle) {
    use tauri::Emitter;

    // T-M3-02：前台应用变化，推给菜单栏窗口（菜单栏自己 1s 拉时间，不等这个）
    let handle = app.clone();
    let r = crate::platform::foreground().subscribe(Box::new(move |front| {
        let payload = serde_json::json!({
            "process": front.process,
            "title": front.title,
            "hwnd": front.hwnd,
        });
        if let Err(e) = handle.emit("menubar:foreground", payload) {
            tracing::debug!(error = %e, "前台事件推送失败");
        }
    }));
    if let Err(e) = r {
        tracing::warn!(error = %e, "前台跟踪订阅失败，菜单栏将退化为轮询");
    }

    // T-M4-11/12：全局快捷键 + 拖动吸附（都在独立线程/钩子里，失败只 WARN）
    crate::parts::mission::install_hotkeys(app);
    crate::parts::mission::install_snap(app);

    // T-M5：恢复上次壁纸 + 全屏自动暂停（失败只 WARN，不阻塞启动）
    crate::wallpaper::restore(app);
    crate::wallpaper::spawn_fullscreen_watch(app.clone());
    // T-M6-08/11：显示器配置对齐 + 热插拔轮询
    let displays = crate::app::displays::sync(app);
    tracing::info!("显示器配置：{} 块屏", displays.entries.len());
    crate::app::displays::spawn_watch(app.clone());

    // §6.15：剪贴板历史（内存态，700ms 轮询序列号）
    crate::app::clipboard_history::spawn_watch(app.clone());

    // §6.9：游戏模式（全屏游戏 → 壁纸停帧、轮询降频）
    crate::app::game_mode::spawn_watch(app.clone());

    // T-M7-04：拉起守护进程（找不到 watchdog exe 时只 WARN，主程序照常跑）
    if crate::app::config::load(app).guard.enabled {
        match crate::app::guard::start(app) {
            Ok(st) => tracing::info!("守护进程：running={} pid={:?}", st.running, st.pid),
            Err(e) => tracing::warn!("守护进程未启动：{e}"),
        }
    }

    // T-M7-07：首次运行直接弹向导（同一个设置窗口，只是起始页不同）
    if crate::app::wizard::pending(app) {
        if let Err(e) = crate::app::settings_window::open_page(app, Some("wizard")) {
            tracing::warn!("打开首次运行向导失败：{e}");
        }
    }

    // T-M3-06/07：只在用户显式开启时隐藏任务栏，并挂看门狗
    let cfg = crate::app::config::load_global();
    if cfg.menubar.hide_taskbar {
        match crate::platform::taskbar().hide() {
            Ok(()) => {
                tracing::info!("已隐藏原任务栏（可在托盘菜单恢复）");
                crate::platform::win32::taskbar::spawn_watchdog(
                    crate::platform::win32::taskbar::WATCHDOG_INTERVAL_MS,
                );
            }
            // 手册 4.4 的坑：精简版系统类名可能不同 → 降级为 WARN，不阻塞启动
            Err(e) => tracing::warn!(error = %e, "隐藏任务栏失败，继续以普通模式启动"),
        }
    }
}

pub fn on_exit(app: &AppHandle) {
    tracing::info!("Desop exiting");
    crate::app::orchestrator::orchestrator().destroy_all();
    let _ = app;
}
