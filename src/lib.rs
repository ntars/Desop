//! Desop：Windows 桌面环境替代层（Dock + 菜单栏 + 小组件 + 灵动岛 + 壁纸引擎）。
//!
//! 单 crate 结构（D-02）。模块职责见手册 §2.2/§2.3。

pub mod app;
pub mod daemon;
pub mod ipc;
pub mod parts;
pub mod platform;
pub mod wallpaper;

use tauri::Manager;

pub fn run() -> anyhow::Result<()> {
    // §6.10：主进程存活互斥体必须在任何窗口创建之前建好，
    // 否则守护可能在「主进程刚起但还没建互斥体」的空档里误判并重复拉起。
    app::single_instance::acquire()?;

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            // 第二次启动：先看是不是右键菜单带过来的 --open/--settings
            if app::cli::apply(app, &argv) {
                return;
            }
            // 否则把已有窗口提到前台
            if let Some(w) = app.get_webview_window("island") {
                let _ = w.set_focus();
            }
        }))
        .setup(|app| {
            app::lifecycle::on_startup(app.handle())
                .map_err(|e| -> Box<dyn std::error::Error> { e.to_string().into() })?;
            // 首次启动就带着 --open/--settings（右键菜单冷启动走这条）
            let argv: Vec<String> = std::env::args().collect();
            app::cli::apply(app.handle(), &argv);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            app::config::cfg_get,
            app::config::cfg_set,
            parts::dock::part_dock_state,
            parts::dock::part_dock_launch,
            parts::dock::part_dock_icon,
            parts::dock::part_dock_set_icon,
            parts::dock::part_dock_clear_icon,
            parts::dock::part_dock_hide,
            parts::dock::part_dock_click,
            parts::dock::part_dock_prefs,
            parts::dock::part_dock_reorder,
            parts::menubar::part_menubar_state,
            parts::menubar::part_menubar_prefs,
            parts::menubar::part_menubar_taskbar,
            parts::menubar::part_menubar_plugins,
            parts::menubar::part_menubar_plugin_toggle,
            parts::menubar::part_menubar_plugin_value,
            parts::menubar::part_menubar_plugin_click,
            parts::menubar::part_menubar_plugin_reveal,
            app::game_mode::part_game_mode_state,
            app::game_mode::part_game_mode_set,
            app::clipboard_history::clip_state,
            app::clipboard_history::clip_pin,
            app::clipboard_history::clip_remove,
            app::clipboard_history::clip_clear,
            app::clipboard_history::clip_use,
            parts::widgets::part_widgets_state,
            parts::widgets::part_widgets_add,
            parts::widgets::part_widgets_move,
            parts::widgets::part_widgets_resize,
            parts::widgets::part_widgets_remove,
            parts::widgets::part_widgets_config,
            parts::widgets::part_widgets_page,
            parts::widgets::part_widgets_region,
            parts::widgets::part_widgets_stats,
            parts::widgets::part_widgets_photos,
            parts::widgets::part_widgets_run,
            parts::island::part_island_state,
            parts::island::part_island_parts,
            parts::island::part_island_prefs,
            parts::island::part_island_resize,
            parts::island::part_island_notify,
            parts::island::part_island_events,
            parts::island::part_island_clear_events,
            parts::island::part_island_timer,
            parts::file_shelf::part_shelf_add,
            parts::file_shelf::part_shelf_list,
            parts::file_shelf::part_shelf_remove,
            parts::file_shelf::part_shelf_clear,
            parts::file_shelf::part_shelf_zip,
            parts::file_shelf::part_shelf_copy,
            parts::file_shelf::part_shelf_reveal,
            parts::mission::part_mission_state,
            parts::mission::part_mission_refresh,
            parts::mission::part_mission_thumb,
            parts::mission::part_mission_open,
            parts::mission::part_mission_close,
            parts::mission::part_mission_activate,
            parts::mission::part_mission_minimize,
            parts::mission::part_mission_kill,
            parts::mission::part_mission_place,
            parts::mission::part_mission_tiles,
            parts::mission::part_mission_desktop,
            parts::mission::part_mission_prefs,
            parts::mission::part_context_status,
            parts::mission::part_context_install,
            parts::mission::part_context_uninstall,
            wallpaper::wp_state,
            wallpaper::wp_monitors,
            wallpaper::wp_set,
            wallpaper::wp_clear,
            wallpaper::wp_stop,
            wallpaper::wp_pause,
            wallpaper::wp_patch,
            wallpaper::wp_pick,
            platform::file_pick,
            wallpaper::playlist::wp_playlist_get,
            wallpaper::playlist::wp_playlist_set,
            wallpaper::playlist::wp_playlist_start,
            wallpaper::playlist::wp_playlist_stop,
            wallpaper::playlist::wp_playlist_next,
            wallpaper::wp_scene_example,
            wallpaper::wp_scene_load,
            app::theme::theme_state,
            app::theme::theme_set,
            app::theme::theme_preset,
            app::theme::theme_reset,
            app::settings_window::settings_open,
            app::settings_window::settings_close,
            app::guard::guard_state,
            app::guard::guard_set,
            app::update::update_check,
            app::update::update_download,
            app::update::update_apply,
            app::update::update_open_page,
            app::wizard::wizard_status,
            app::wizard::wizard_finish,
            app::wizard::wizard_skip,
            app::wizard::wizard_open_config_dir,
            app::uninstall::uninstall_inspect,
            app::uninstall::uninstall_purge,
            app::autostart::autostart_get,
            app::autostart::autostart_set,
            app::displays::displays_state,
            app::displays::displays_set,
            app::displays::displays_set_all,
            app::displays::displays_resync,
            app::displays::display_resolve,
            app::snapshots::profile_list,
            app::snapshots::profile_save,
            app::snapshots::profile_apply,
            app::snapshots::profile_delete,
            app::snapshots::profile_export,
            app::snapshots::profile_export_auto,
            app::snapshots::profile_import,
        ])
        .build(tauri::generate_context!())?
        .run(|_app, event| {
            // R-DES-06：退出时必须把任务栏还回去，否则用户卸载前会一直看不到任务栏。
            // 隐藏状态只在配置里记着，这里不判断配置，直接 show（幂等）。
            if let tauri::RunEvent::Exit = event {
                platform::taskbar().show().ok();
                // T-M7-04：先写「再见标记」再走，否则守护进程会把我们拉回来
                app::guard::farewell();
            }
        });
    Ok(())
}
