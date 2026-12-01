//! 系统托盘（T-M4-07 / T-M4-08）：常驻通知区的主控入口。
//!
//! R-DES-06 的硬要求：菜单里必须有「显示/隐藏任务栏」。用户隐藏任务栏后如果找不到
//! 恢复入口，就只能重启 explorer——这条路径从这里守住。

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

pub const TRAY_ID: &str = "desop-tray";
pub const ICON_PNG: &[u8] = include_bytes!("../../assets/icons/tray.png");

/// 菜单项 id → 文案（单测断言 id 稳定，避免改文案时把事件接错）。
pub const MENU: &[(&str, &str)] = &[
    ("toggle_taskbar", "显示/隐藏任务栏"),
    ("toggle_island", "显示/隐藏灵动岛"),
    ("mission", "调度中心"),
    ("desktop_prev", "上一个虚拟桌面"),
    ("desktop_next", "下一个虚拟桌面"),
    ("context_menu", "注册「用 Desop 打开」"),
    ("settings", "设置…"),
    ("about", "关于 Desop"),
    ("quit", "退出"),
];

pub fn install(app: &tauri::AppHandle) -> tauri::Result<()> {
    let mut items: Vec<MenuItem<tauri::Wry>> = Vec::new();
    for (id, label) in MENU {
        items.push(MenuItem::with_id(app, *id, *label, true, None::<&str>)?);
    }
    let sep = PredefinedMenuItem::separator(app)?;
    // 分组：部件开关 / 会话与窗口 / 设置与退出
    let refs: Vec<&dyn tauri::menu::IsMenuItem<tauri::Wry>> = vec![
        &items[0], &items[1], &sep, &items[2], &items[3], &items[4], &items[5], &sep, &items[6],
        &items[7], &sep, &items[8],
    ];
    let menu = Menu::with_items(app, &refs)?;

    let icon = match app.default_window_icon() {
        Some(i) => i.clone(),
        None => tauri::image::Image::from_bytes(ICON_PNG)?,
    };

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .tooltip("Desop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| handle_menu(app, event.id.as_ref()))
        .on_tray_icon_event(|tray, event| {
            // 左键单击：把灵动岛叫出来（相当于 macOS 点菜单栏图标）
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(w) = tray.app_handle().get_webview_window("island") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn handle_menu(app: &tauri::AppHandle, id: &str) {
    match id {
        "toggle_taskbar" => toggle_taskbar(),
        "toggle_island" => toggle_island(app),
        "mission" => crate::parts::mission::toggle(app),
        "desktop_prev" => crate::parts::mission::handle_action(app, "desktop_prev"),
        "desktop_next" => crate::parts::mission::handle_action(app, "desktop_next"),
        "context_menu" => toggle_context_menu(app),
        "settings" => open_settings(app),
        "about" => about(),
        "quit" => app.exit(0),
        other => tracing::warn!(id = other, "未知托盘菜单项"),
    }
}

/// 任务栏开关：配置是唯一真源（`menubar.hide_taskbar`），这里改完还要处理看门狗。
fn toggle_taskbar() {
    let mut cfg = crate::app::config::load_global();
    let hide = !cfg.menubar.hide_taskbar;
    let r = if hide {
        crate::platform::taskbar().hide()
    } else {
        crate::platform::taskbar().show()
    };
    match r {
        Ok(()) => {
            cfg.menubar.hide_taskbar = hide;
            if hide {
                crate::parts::menubar::ensure_taskbar_watchdog();
            } else {
                crate::platform::taskbar().stop_watchdog();
                crate::parts::menubar::stop_taskbar_watchdog();
            }
            if let Err(e) = crate::app::config::save_global(&cfg) {
                tracing::warn!(error = %e, "保存任务栏开关失败");
            }
            tracing::info!(hide, "托盘切换任务栏");
        }
        Err(e) => tracing::warn!(error = %e, "托盘切换任务栏失败"),
    }
}

fn toggle_island(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("island") {
        match w.is_visible() {
            Ok(true) => {
                let _ = w.hide();
            }
            _ => {
                let _ = w.show();
            }
        }
    }
}

/// T-M4-14：一个菜单项来回切（已注册则卸载）。设置页有同一个开关。
fn toggle_context_menu(app: &tauri::AppHandle) {
    let cfg = crate::app::config::load_global();
    if cfg.context_menu.enabled {
        crate::parts::mission::uninstall_context_menu(app);
    } else {
        crate::parts::mission::install_context_menu(app);
    }
}

/// 打开独立设置窗口（不存在则创建）。
fn open_settings(app: &tauri::AppHandle) {
    use tauri::Emitter;
    let _ = app.emit("desop:open-settings", ());
    if let Err(e) = crate::app::settings_window::open(app) {
        tracing::warn!(error = %e, "打开设置窗口失败");
    }
    if let Some(w) = app.get_webview_window("dock") {
        let _ = w.show();
    }
}

fn about() {
    #[cfg(windows)]
    crate::platform::win32::dialog::about();
    #[cfg(not(windows))]
    tracing::info!("Desop {}（开发预览）", env!("CARGO_PKG_VERSION"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_covers_m4_exit_criteria() {
        let ids: Vec<&str> = MENU.iter().map(|(id, _)| *id).collect();
        // 手册 16.5：托盘常驻 + 菜单完整（含「显示任务栏」）+ 调度中心入口
        for required in [
            "toggle_taskbar",
            "toggle_island",
            "mission",
            "desktop_prev",
            "desktop_next",
            "context_menu",
            "settings",
            "about",
            "quit",
        ] {
            assert!(ids.contains(&required), "缺少托盘菜单项 {required}");
        }
        assert_eq!(ids.len(), 9, "MENU 与 install() 里的索引分组必须同步");
    }

    #[test]
    fn tray_icon_bytes_are_png() {
        assert_eq!(&ICON_PNG[1..4], b"PNG");
    }
}
