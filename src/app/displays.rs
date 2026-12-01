//! 多屏逐屏配置 + 主副屏识别 + 热插拔（T-M6-08 / 09 / 11）。
//!
//! 设计取向：
//! - 每块屏一条 `DisplayEntry`，存的是「这块屏该显示哪些部件」，重启后按屏 id 匹配恢复；
//! - 主屏全开，副屏**默认精简**（`compact = true`，关小组件与灵动岛）——
//!   副屏多是竖屏或副显，堆满部件只会碍事；
//! - 屏 id 用系统给的名字（`\\.\DISPLAY1` 之类）。名字不稳时退回 `DISPLAY{n}`，
//!   顺序变了会把配置认错，所以 `sync` 只信「同名匹配」。
//!
//! 热插拔靠轮询（2s）。Windows 有 `WM_DISPLAYCHANGE`，但它要窗口过程接收，
//! 而我们的窗口都在 WebView 里；轮询 2s 的开销可以忽略，且不会漏事件。

use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

use crate::wallpaper::MonitorView;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DisplayEntry {
    pub id: String,
    pub name: String,
    pub primary: bool,
    pub scale: f64,
    /// 精简模式：副屏默认开。开时部件按下面的开关显示，且 Dock 只留图标。
    pub compact: bool,
    pub dock: bool,
    pub menubar: bool,
    pub widgets: bool,
    pub island: bool,
}

impl DisplayEntry {
    /// 新屏第一次出现时的默认配置。
    pub fn default_for(m: &MonitorView) -> Self {
        let primary = m.primary;
        Self {
            id: m.id.clone(),
            name: if m.id.is_empty() {
                "未命名显示器".to_string()
            } else {
                m.id.clone()
            },
            primary,
            scale: m.scale,
            compact: !primary,
            dock: true,
            menubar: true,
            widgets: primary,
            island: primary,
        }
    }

    fn same(&self, m: &MonitorView) -> bool {
        self.id == m.id
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DisplaysConfig {
    pub entries: Vec<DisplayEntry>,
    /// 关掉后副屏也按主屏那套显示（用户手动改了副屏开关即视为关掉）
    pub auto_compact: bool,
}

impl Default for DisplaysConfig {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            auto_compact: true,
        }
    }
}

impl DisplaysConfig {
    pub fn get(&self, id: &str) -> Option<&DisplayEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn entry_or_default(&self, m: &MonitorView) -> DisplayEntry {
        self.get(&m.id)
            .cloned()
            .unwrap_or_else(|| DisplayEntry::default_for(m))
    }
}

/// 把真实显示器列表与配置对齐：新屏补默认、老屏刷新 primary/scale、消失的屏移出列表。
///
/// 返回 (新配置, 是否有变化)。「有变化」才写盘，免得每次轮询都动文件。
pub fn sync_with(cfg: &mut DisplaysConfig, monitors: &[MonitorView]) -> bool {
    let mut changed = false;
    let mut next: Vec<DisplayEntry> = Vec::with_capacity(monitors.len());
    for m in monitors {
        match cfg.entries.iter().find(|e| e.same(m)) {
            Some(old) => {
                let mut e = old.clone();
                if e.primary != m.primary {
                    e.primary = m.primary;
                    changed = true;
                }
                if (e.scale - m.scale).abs() > 0.001 {
                    e.scale = m.scale;
                    changed = true;
                }
                if e.name.is_empty() {
                    e.name = m.id.clone();
                    changed = true;
                }
                next.push(e);
            }
            None => {
                next.push(DisplayEntry::default_for(m));
                changed = true;
            }
        }
    }
    // 顺序/数量变了也算变化：屏 A、B 互换主副后布局要跟着重排
    if next.len() != cfg.entries.len()
        || next
            .iter()
            .zip(cfg.entries.iter())
            .any(|(a, b)| a.id != b.id)
    {
        changed = true;
    }
    if changed {
        cfg.entries = next;
    }
    changed
}

fn real_monitors(app: &tauri::AppHandle) -> Vec<MonitorView> {
    crate::wallpaper::monitors(app)
}

pub fn sync(app: &tauri::AppHandle) -> DisplaysConfig {
    let mut cfg = crate::app::config::load(app).displays;
    let mons = real_monitors(app);
    if sync_with(&mut cfg, &mons) {
        let mut full = crate::app::config::load(app);
        full.displays = cfg.clone();
        if let Err(e) = crate::app::config::save(app, &full) {
            tracing::warn!("写显示器配置失败：{e}");
        }
    }
    cfg
}

pub fn set_entry(app: &tauri::AppHandle, entry: DisplayEntry) -> DisplaysConfig {
    let mut full = crate::app::config::load(app);
    match full.displays.entries.iter_mut().find(|e| e.id == entry.id) {
        Some(slot) => *slot = entry,
        None => full.displays.entries.push(entry),
    }
    let _ = crate::app::config::save(app, &full);
    let _ = app.emit("display:changed", full.displays.clone());
    full.displays
}

/// 显示某块屏当前该开哪些部件（前端部件窗口问这一个就够）。
pub fn resolve(app: &tauri::AppHandle, id: &str) -> DisplayEntry {
    let cfg = crate::app::config::load(app).displays;
    match cfg.get(id) {
        Some(e) => e.clone(),
        None => {
            let mons = real_monitors(app);
            match mons.iter().find(|m| m.id == id) {
                Some(m) => cfg.entry_or_default(m),
                None => DisplayEntry {
                    id: id.to_string(),
                    name: id.to_string(),
                    primary: false,
                    scale: 1.0,
                    compact: true,
                    dock: true,
                    menubar: true,
                    widgets: false,
                    island: false,
                },
            }
        }
    }
}

static WATCHING: AtomicBool = AtomicBool::new(false);

/// 热插拔监听（T-M6-11）：2 秒轮询一次显示器数量/名称，变化就同步配置并广播。
pub fn spawn_watch(app: tauri::AppHandle) {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(move || {
        let mut last: Vec<String> = real_monitors(&app).into_iter().map(|m| m.id).collect();
        loop {
            std::thread::sleep(std::time::Duration::from_secs(2));
            let now: Vec<MonitorView> = real_monitors(&app);
            let ids: Vec<String> = now.iter().map(|m| m.id.clone()).collect();
            if ids == last {
                continue;
            }
            tracing::info!("显示器变化：{:?} → {:?}", last, ids);
            last = ids;
            let cfg = sync(&app);
            let _ = app.emit("display:changed", cfg);
            // 壁纸层要按新的屏幕拓扑重铺
            if let Some(w) = app.get_webview_window("wallpaper") {
                if let Ok(Some(p)) = app.primary_monitor() {
                    let s = p.size().to_logical::<f64>(p.scale_factor());
                    let _ = w.set_size(tauri::LogicalSize::new(s.width, s.height));
                }
            }
        }
    });
}

// ───────────────────────── 命令 ─────────────────────────

#[tauri::command]
pub fn displays_state(app: tauri::AppHandle) -> DisplaysConfig {
    sync(&app)
}

#[tauri::command]
pub fn displays_set(app: tauri::AppHandle, entry: DisplayEntry) -> DisplaysConfig {
    set_entry(&app, entry)
}

#[tauri::command]
pub fn displays_set_all(app: tauri::AppHandle, cfg: DisplaysConfig) -> DisplaysConfig {
    let mut full = crate::app::config::load(&app);
    full.displays = cfg;
    let _ = crate::app::config::save(&app, &full);
    let _ = app.emit("display:changed", full.displays.clone());
    full.displays
}

#[tauri::command]
pub fn displays_resync(app: tauri::AppHandle) -> DisplaysConfig {
    sync(&app)
}

#[tauri::command]
pub fn display_resolve(app: tauri::AppHandle, id: String) -> DisplayEntry {
    resolve(&app, &id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(id: &str, primary: bool, scale: f64) -> MonitorView {
        MonitorView {
            id: id.into(),
            width: 1920,
            height: 1080,
            x: 0,
            y: 0,
            scale,
            primary,
        }
    }

    #[test]
    fn secondary_defaults_to_compact() {
        let e = DisplayEntry::default_for(&mon("B", false, 1.5));
        assert!(e.compact, "副屏默认精简");
        assert!(!e.widgets, "副屏默认不铺小组件");
        assert!(!e.island, "副屏默认不显示灵动岛");
        assert!(e.dock && e.menubar, "Dock 与菜单栏仍要有，否则没法操作");
    }

    #[test]
    fn primary_defaults_to_full() {
        let e = DisplayEntry::default_for(&mon("A", true, 1.0));
        assert!(!e.compact);
        assert!(e.widgets && e.island && e.dock && e.menubar);
    }

    #[test]
    fn sync_adds_new_and_drops_removed() {
        let mut cfg = DisplaysConfig::default();
        assert!(sync_with(&mut cfg, &[mon("A", true, 1.0)]));
        assert_eq!(cfg.entries.len(), 1);
        assert!(sync_with(
            &mut cfg,
            &[mon("A", true, 1.0), mon("B", false, 2.0)]
        ));
        assert_eq!(cfg.entries.len(), 2);
        assert!(sync_with(&mut cfg, &[mon("A", true, 1.0)]));
        assert_eq!(cfg.entries.len(), 1, "拔掉的屏要移出列表");
    }

    #[test]
    fn sync_keeps_user_toggles() {
        let mut cfg = DisplaysConfig::default();
        sync_with(&mut cfg, &[mon("A", true, 1.0)]);
        cfg.entries[0].widgets = false;
        cfg.entries[0].compact = true;
        // 只是主屏标志没变、缩放没变 → 不该动用户设置
        assert!(!sync_with(&mut cfg, &[mon("A", true, 1.0)]));
        assert!(!cfg.entries[0].widgets);
        assert!(cfg.entries[0].compact);
    }

    #[test]
    fn sync_updates_primary_and_scale() {
        let mut cfg = DisplaysConfig::default();
        sync_with(&mut cfg, &[mon("A", true, 1.0)]);
        assert!(sync_with(&mut cfg, &[mon("A", true, 1.75)]));
        assert!((cfg.entries[0].scale - 1.75).abs() < 1e-9);
    }

    #[test]
    fn unknown_display_resolves_to_compact() {
        let cfg = DisplaysConfig::default();
        let e = cfg.entry_or_default(&mon("Z", false, 1.0));
        assert!(e.compact);
    }

    #[test]
    fn roundtrips_through_json() {
        let mut cfg = DisplaysConfig::default();
        sync_with(&mut cfg, &[mon("A", true, 1.0), mon("B", false, 1.5)]);
        let body = serde_json::to_string(&cfg).unwrap();
        assert!(body.contains("autoCompact"), "前端读 camelCase：{body}");
        let back: DisplaysConfig = serde_json::from_str(&body).unwrap();
        assert_eq!(back, cfg);
    }
}
