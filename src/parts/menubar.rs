//! 顶部菜单栏（M3）：前台应用名 + 应用菜单 + 系统状态项。
//!
//! 数据是「拉」的：前端每秒拉一次 `part_menubar_state`（时间要秒级），
//! 前台应用变化另有 `menubar:foreground` 事件推送，避免 1s 内多次切换时丢帧。

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::Manager;

use crate::platform::{self, LocalClock, MenuEntry, SysSnapshot};

/// 五项系统状态（手册 T-M3-04）。
pub const STATUS_KINDS: [&str; 5] = ["time", "battery", "volume", "network", "ime"];

pub const DEFAULT_HEIGHT: u32 = 28;
pub const MIN_HEIGHT: u32 = 20;
pub const MAX_HEIGHT: u32 = 48;

/// T-M3-07 看门狗轮询间隔：1s 足够快（用户看不到任务栏闪回），也足够省 CPU。
pub const TASKBAR_WATCHDOG_MS: u64 = 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusItem {
    pub id: String,
    pub kind: String,
    pub visible: bool,
}

impl StatusItem {
    fn new(kind: &str, visible: bool) -> Self {
        Self {
            id: format!("status-{kind}"),
            kind: kind.to_string(),
            visible,
        }
    }
}

/// 默认五项全开（T-M3-04 要求「五项都显示」）。
pub fn default_status_items() -> Vec<StatusItem> {
    STATUS_KINDS
        .iter()
        .map(|k| StatusItem::new(k, true))
        .collect()
}

/// 手册 T-M3-05：勾选显示哪些、拖拽排序。排序即数组顺序。
pub fn normalize_status_items(items: &[StatusItem]) -> Vec<StatusItem> {
    let mut out: Vec<StatusItem> = items
        .iter()
        .filter(|i| STATUS_KINDS.contains(&i.kind.as_str()))
        .cloned()
        .collect();
    // 补齐缺失的项（关掉但保留在列表里，用户可再次打开）
    for kind in STATUS_KINDS {
        if !out.iter().any(|i| i.kind == kind) {
            out.push(StatusItem::new(kind, false));
        }
    }
    out.dedup_by(|a, b| a.kind == b.kind);
    out
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MenubarConfig {
    pub enabled: bool,
    /// 栏高（px，20–48）
    pub height: u32,
    pub show_app_name: bool,
    pub show_menus: bool,
    /// 隐藏原任务栏（T-M3-06）。默认关闭：一开机就吞掉用户任务栏风险太大，
    /// 必须由用户在设置/托盘里显式开启（R-DES-06 的恢复入口见托盘菜单）。
    pub hide_taskbar: bool,
    pub status_items: Vec<StatusItem>,
}

impl Default for MenubarConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            height: DEFAULT_HEIGHT,
            show_app_name: true,
            show_menus: true,
            hide_taskbar: false,
            status_items: default_status_items(),
        }
    }
}

impl MenubarConfig {
    pub fn clamped_height(&self) -> u32 {
        self.height.clamp(MIN_HEIGHT, MAX_HEIGHT)
    }

    /// 只保留可见项、保持用户排序（T-M3-05）。
    pub fn visible_items(&self) -> Vec<&StatusItem> {
        self.status_items.iter().filter(|i| i.visible).collect()
    }
}

const WEEKDAY_ZH: [&str; 7] = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

/// `14:05`（T-M3-04 时间项）。
pub fn format_time(c: &LocalClock) -> String {
    format!("{:02}:{:02}", c.hour, c.minute)
}

/// `11月30日 周日`。
pub fn format_date(c: &LocalClock) -> String {
    let wd = WEEKDAY_ZH.get(c.weekday as usize).copied().unwrap_or("");
    format!("{}月{}日 {}", c.month, c.day, wd)
}

/// 电池文案：无电池返回 `—`，充电中带 `+`。
pub fn format_battery(percent: Option<i32>, charging: bool) -> String {
    match percent {
        None => "—".into(),
        Some(p) if p < 0 => "⌁".into(),
        Some(p) if charging => format!("{p}%+"),
        Some(p) => format!("{p}%"),
    }
}

pub fn format_volume(percent: u8, muted: bool) -> String {
    if muted || percent == 0 {
        "静音".into()
    } else {
        format!("{percent}%")
    }
}

pub fn format_network(online: bool) -> String {
    if online {
        "已连接".into()
    } else {
        "离线".into()
    }
}

/// 五项状态项实时值（T-M3-04）。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StatusView {
    pub time: String,
    pub date: String,
    pub battery: String,
    pub battery_percent: Option<i32>,
    pub battery_charging: bool,
    pub volume: String,
    pub network: String,
    pub ime: String,
}

pub fn status_view(clock: &LocalClock, snap: &SysSnapshot) -> StatusView {
    StatusView {
        time: format_time(clock),
        date: format_date(clock),
        battery: format_battery(snap.battery_percent, snap.battery_charging),
        battery_percent: snap.battery_percent,
        battery_charging: snap.battery_charging,
        volume: format_volume(snap.volume_percent, snap.volume_muted),
        network: format_network(snap.online),
        ime: if snap.input_method.is_empty() {
            "EN".into()
        } else {
            snap.input_method.clone()
        },
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MenuView {
    pub label: String,
    pub id: u32,
    pub children: Vec<MenuView>,
}

/// 平台菜单 → 前端视图（只保留标签与层级，T-M3-03）。
pub fn menu_view(entries: &[MenuEntry], depth: u32) -> Vec<MenuView> {
    if depth > 2 {
        return Vec::new();
    }
    entries
        .iter()
        .map(|e| MenuView {
            label: e.label.clone(),
            id: e.id,
            children: e
                .children
                .as_deref()
                .map(|c| menu_view(c, depth + 1))
                .unwrap_or_default(),
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppView {
    pub process: String,
    pub title: String,
    pub menus: Vec<MenuView>,
}

impl Default for AppView {
    fn default() -> Self {
        Self {
            process: "Desop".into(),
            title: "桌面".into(),
            menus: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MenubarState {
    pub height: u32,
    pub show_app_name: bool,
    pub show_menus: bool,
    /// 当前配置是否要求隐藏原任务栏（前端据此画勾选态）。
    pub hide_taskbar: bool,
    pub status_items: Vec<StatusItem>,
    pub status: StatusView,
    pub app: AppView,
}

fn cfg() -> MenubarConfig {
    crate::app::config::load_global().menubar
}

fn save_cfg(m: MenubarConfig) -> Result<(), String> {
    let mut all = crate::app::config::load_global();
    all.menubar = m;
    crate::app::config::save_global(&all)
}

/// 聚合当前菜单栏状态。失败一律降级，不阻塞渲染。
pub fn current_state(with_menus: bool) -> MenubarState {
    let c = cfg();
    let clock = platform::clock().now();
    let snap = platform::sysinfo().snapshot().unwrap_or_default();
    let front = platform::foreground().current();

    let app = if front.process.is_empty() && front.title.is_empty() {
        AppView::default()
    } else {
        AppView {
            process: front.process.clone(),
            title: front.title.clone(),
            menus: if with_menus && c.show_menus {
                menu_view(&platform::foreground().menus(), 0)
            } else {
                Vec::new()
            },
        }
    };

    MenubarState {
        height: c.clamped_height(),
        show_app_name: c.show_app_name,
        show_menus: c.show_menus,
        hide_taskbar: c.hide_taskbar,
        status_items: c.status_items.clone(),
        status: status_view(&clock, &snap),
        app,
    }
}

#[tauri::command]
pub fn part_menubar_state(with_menus: Option<bool>) -> Result<String, String> {
    let s = current_state(with_menus.unwrap_or(true));
    serde_json::to_string(&s).map_err(|e| format!("菜单栏状态序列化失败：{e}"))
}

#[tauri::command]
pub fn part_menubar_prefs(
    height: Option<u32>,
    show_app_name: Option<bool>,
    show_menus: Option<bool>,
    hide_taskbar: Option<bool>,
    status_items: Option<Vec<StatusItem>>,
) -> Result<String, String> {
    let mut c = cfg();
    if let Some(h) = height {
        c.height = h.clamp(MIN_HEIGHT, MAX_HEIGHT);
    }
    if let Some(v) = show_app_name {
        c.show_app_name = v;
    }
    if let Some(v) = show_menus {
        c.show_menus = v;
    }
    if let Some(items) = status_items {
        c.status_items = normalize_status_items(&items);
    }
    let taskbar_toggle = hide_taskbar.filter(|v| *v != c.hide_taskbar);
    if let Some(v) = hide_taskbar {
        c.hide_taskbar = v;
    }
    save_cfg(c)?;
    // T-M3-06/07：配置项与实际任务栏状态保持一致，失败只记 WARN——
    // 用户可能在精简系统上运行，找不到任务栏不该让整个设置保存失败。
    if let Some(v) = taskbar_toggle {
        let r = if v {
            platform::taskbar().hide()
        } else {
            platform::taskbar().show()
        };
        match r {
            Ok(()) if v => ensure_taskbar_watchdog(),
            Ok(()) => {
                // 关掉隐藏：先让看门狗停手，再把 WATCHDOG_STARTED 复位，
                // 否则下次开启时 ensure_taskbar_watchdog 以为线程还活着、直接返回。
                platform::taskbar().stop_watchdog();
                WATCHDOG_STARTED.store(false, Ordering::SeqCst);
            }
            Err(e) => tracing::warn!(error = %e, "按配置切换任务栏失败"),
        }
    }
    part_menubar_state(Some(false))
}

/// 看门狗线程是否已启动。多次开启隐藏任务栏时不能重复起线程。
static WATCHDOG_STARTED: AtomicBool = AtomicBool::new(false);

/// T-M3-07：任务栏被 Explorer 重启带回来时重新隐藏。
///
/// 用 `swap` 而不是 `load` 再 `store`：并发调用（托盘菜单 + 设置页同时点）
/// 只有一个能拿到 `false`，其余直接返回，因此不会出现两个轮询线程互相打断。
pub(crate) fn stop_taskbar_watchdog() {
    crate::platform::taskbar().stop_watchdog();
    WATCHDOG_STARTED.store(false, std::sync::atomic::Ordering::SeqCst);
}

pub(crate) fn ensure_taskbar_watchdog() {
    if WATCHDOG_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    platform::taskbar().spawn_watchdog(TASKBAR_WATCHDOG_MS);
    tracing::info!("任务栏看门狗已启动");
}

/// T-M3-06：隐藏/恢复原任务栏。托盘菜单也必须能调到这里（R-DES-06）。
#[tauri::command]
pub fn part_menubar_taskbar(hide: bool) -> Result<bool, String> {
    let r = if hide {
        platform::taskbar().hide()
    } else {
        platform::taskbar().show()
    };
    r.map_err(|e| format!("{}任务栏失败：{e}", if hide { "隐藏" } else { "显示" }))?;
    if hide {
        ensure_taskbar_watchdog();
    }
    platform::taskbar()
        .is_hidden()
        .map_err(|e| format!("查询任务栏状态失败：{e}"))
}

/// 菜单栏窗口句柄（供托盘「显示任务栏」等调用方复用）。
pub fn menubar_window(app: &tauri::AppHandle) -> Option<tauri::WebviewWindow> {
    app.get_webview_window("menubar")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock(y: u16, m: u8, d: u8, wd: u8, h: u8, mi: u8) -> LocalClock {
        LocalClock {
            year: y,
            month: m,
            day: d,
            weekday: wd,
            hour: h,
            minute: mi,
            second: 0,
        }
    }

    #[test]
    fn menubar_time_is_zero_padded() {
        assert_eq!(format_time(&clock(2026, 11, 30, 1, 9, 5)), "09:05");
    }

    #[test]
    fn menubar_date_shows_chinese_weekday() {
        assert_eq!(format_date(&clock(2026, 11, 30, 1, 0, 0)), "11月30日 周一");
    }

    #[test]
    fn menubar_battery_cases() {
        assert_eq!(format_battery(None, false), "—");
        assert_eq!(format_battery(Some(-1), true), "⌁");
        assert_eq!(format_battery(Some(80), true), "80%+");
        assert_eq!(format_battery(Some(15), false), "15%");
    }

    #[test]
    fn menubar_status_items_normalize_keeps_order_and_fills() {
        let given = vec![
            StatusItem::new("ime", true),
            StatusItem::new("bogus", true),
            StatusItem::new("time", false),
        ];
        let out = normalize_status_items(&given);
        assert_eq!(out.len(), STATUS_KINDS.len());
        assert_eq!(out[0].kind, "ime");
        assert_eq!(out[1].kind, "time");
        assert!(!out[1].visible);
        // 剩余三项补齐为隐藏
        assert!(out[2..].iter().all(|i| !i.visible));
    }

    #[test]
    fn menubar_visible_items_filters_hidden() {
        let mut c = MenubarConfig::default();
        c.status_items[0].visible = false;
        assert!(c.visible_items().iter().all(|i| i.kind != "time"));
        assert_eq!(c.visible_items().len(), 4);
    }

    #[test]
    fn menubar_height_is_clamped() {
        let tall = MenubarConfig {
            height: 200,
            ..Default::default()
        };
        assert_eq!(tall.clamped_height(), MAX_HEIGHT);
        let flat = MenubarConfig {
            height: 1,
            ..Default::default()
        };
        assert_eq!(flat.clamped_height(), MIN_HEIGHT);
    }

    #[test]
    fn menubar_default_keeps_taskbar_visible() {
        // R-DES-06 的安全默认：不隐藏用户任务栏，必须由人显式开启。
        assert!(!MenubarConfig::default().hide_taskbar);
        assert_eq!(TASKBAR_WATCHDOG_MS, 1000);
    }

    #[test]
    fn menubar_menu_view_maps_children() {
        let src = vec![MenuEntry {
            label: "文件".into(),
            enabled: true,
            id: 1,
            children: Some(vec![MenuEntry {
                label: "新建".into(),
                enabled: true,
                id: 2,
                children: None,
            }]),
        }];
        let v = menu_view(&src, 0);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].label, "文件");
        assert_eq!(v[0].children[0].label, "新建");
    }

    #[test]
    fn menubar_status_view_composes_all_five() {
        let snap = SysSnapshot {
            battery_percent: Some(66),
            battery_charging: true,
            volume_percent: 40,
            volume_muted: false,
            online: true,
            input_method: "中文(简体)".into(),
            ..Default::default()
        };
        let v = status_view(&clock(2026, 11, 30, 1, 14, 5), &snap);
        assert_eq!(v.time, "14:05");
        assert_eq!(v.battery, "66%+");
        assert_eq!(v.volume, "40%");
        assert_eq!(v.network, "已连接");
        assert_eq!(v.ime, "中文(简体)");
    }
}
