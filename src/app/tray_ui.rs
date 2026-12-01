//! 系统托盘（T-M4-07 / T-M4-08）：常驻通知区的主控入口。
//!
//! R-DES-06 的硬要求：菜单里必须有「显示/隐藏任务栏」。用户隐藏任务栏后如果找不到
//! 恢复入口，就只能重启 explorer——这条路径从这里守住。

use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

pub const TRAY_ID: &str = "desop-tray";
pub const ICON_PNG: &[u8] = include_bytes!("../../assets/icons/tray.png");

/// 一个子菜单分组（§6.7）。顶层只留「设置/关于/退出」，
/// 其余按「部件 / 窗口与桌面 / 系统集成」三组收进子菜单——
/// 项一多平铺就找不到东西，macOS 的托盘菜单也是这么分的。
pub struct MenuGroup {
    pub id: &'static str,
    pub label: &'static str,
    pub items: &'static [(&'static str, &'static str)],
}

pub const GROUPS: &[MenuGroup] = &[
    MenuGroup {
        id: "parts",
        label: "部件",
        items: &[
            ("toggle_taskbar", "任务栏"),
            ("toggle_island", "灵动岛"),
            ("toggle_widgets", "小组件"),
            ("toggle_wallpaper", "动态壁纸"),
        ],
    },
    MenuGroup {
        id: "windows",
        label: "窗口与桌面",
        items: &[
            ("mission", "调度中心"),
            ("desktop_prev", "上一个虚拟桌面"),
            ("desktop_next", "下一个虚拟桌面"),
        ],
    },
    MenuGroup {
        id: "integration",
        label: "系统集成",
        items: &[("context_menu", "资源管理器右键菜单")],
    },
];

/// 顶层项（不进子菜单）。
pub const TOP: &[(&str, &str)] = &[
    ("settings", "设置…"),
    ("about", "关于 Desop"),
    ("quit", "退出"),
];

/// 全部菜单项 id 的扁平视图，给单测与诊断用。
pub fn all_ids() -> Vec<&'static str> {
    GROUPS
        .iter()
        .flat_map(|g| g.items.iter().map(|(id, _)| *id))
        .chain(TOP.iter().map(|(id, _)| *id))
        .collect()
}

pub fn install(app: &tauri::AppHandle) -> tauri::Result<()> {
    // 每个子菜单自己持有 MenuItem，生命周期靠 `Menu` 持有引用链；
    // 这里把 MenuItem 先装进 Vec 再借用，避免临时值被提前 drop。
    let mut owned: Vec<MenuItem<tauri::Wry>> = Vec::new();
    let mut submenus: Vec<Submenu<tauri::Wry>> = Vec::new();
    for g in GROUPS {
        let start = owned.len();
        for (id, label) in g.items {
            owned.push(MenuItem::with_id(app, *id, *label, true, None::<&str>)?);
        }
        let refs: Vec<&dyn IsMenuItem<tauri::Wry>> = owned[start..]
            .iter()
            .map(|i| i as &dyn IsMenuItem<tauri::Wry>)
            .collect();
        submenus.push(Submenu::with_items(app, g.label, true, &refs)?);
    }

    let mut top_items: Vec<MenuItem<tauri::Wry>> = Vec::new();
    for (id, label) in TOP {
        top_items.push(MenuItem::with_id(app, *id, *label, true, None::<&str>)?);
    }

    let sep = PredefinedMenuItem::separator(app)?;
    let mut refs: Vec<&dyn IsMenuItem<tauri::Wry>> = Vec::new();
    for sm in &submenus {
        refs.push(sm);
    }
    refs.push(&sep);
    refs.push(&top_items[0]);
    refs.push(&top_items[1]);
    refs.push(&top_items[2]);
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
        "toggle_widgets" => toggle_widgets(app),
        "toggle_wallpaper" => toggle_wallpaper(app),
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

fn toggle_widgets(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("widgets") {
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

/// 动态壁纸暂停/恢复。走 `set_paused` 而不是直接改窗口，
/// 这样视频/Canvas 两条渲染路径都会真的停下来（R-DES-13）。
fn toggle_wallpaper(app: &tauri::AppHandle) {
    let now = crate::wallpaper::build_state(app).paused;
    crate::wallpaper::set_paused(app, !now);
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
        let ids = all_ids();
        // 手册 16.5：托盘常驻 + 菜单完整（含「显示任务栏」）+ 调度中心入口
        for required in [
            "toggle_taskbar",
            "toggle_island",
            "toggle_widgets",
            "toggle_wallpaper",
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
        assert_eq!(ids.len(), 11, "新增菜单项要同时更新这里");
    }

    #[test]
    fn menu_ids_are_unique_and_grouped() {
        let ids = all_ids();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len(), "菜单 id 不能重复，否则事件会接错");

        // §6.7：顶层只留三项，其余都进子菜单（平铺超过 6 项就找不着了）
        assert_eq!(TOP.len(), 3);
        assert_eq!(
            TOP.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
            ["settings", "about", "quit"]
        );
        assert!(GROUPS.iter().all(|g| !g.items.is_empty()), "空子菜单不合法");
        assert!(
            GROUPS
                .iter()
                .flat_map(|g| g.items.iter())
                .all(|(id, _)| !TOP.iter().any(|(t, _)| t == id)),
            "同一项不能既在子菜单又在顶层"
        );
    }

    #[test]
    fn every_menu_id_has_a_handler_branch() {
        // 菜单点了没反应是最难查的 bug：源码里必须每个 id 都有 match 分支
        let src = include_str!("tray_ui.rs");
        for id in all_ids() {
            assert!(
                src.contains(&format!("\"{id}\" =>")),
                "{id} 没有对应的 handle_menu 分支"
            );
        }
    }

    #[test]
    fn tray_icon_bytes_are_png() {
        assert_eq!(&ICON_PNG[1..4], b"PNG");
    }
}
