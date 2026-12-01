//! 调度中心（T-M4-09 / 10 / 12 / 13）：窗口总览、磁贴布局、虚拟桌面切换。
//!
//! 手势本体（Precision Touchpad 的三指/四指）需要解析 `WM_INPUT` 的 HID 报告，
//! 各厂商触控板格式不同，且 Windows 没有公开的「三指手势」API（`WM_GESTURE` 只覆盖
//! 触屏/精密触控板的缩放平移）。所以这里按手册 §4.5 的降级路径实现：**全局快捷键**
//! 触发同一套动作（`Ctrl+Alt+Space` 开调度中心、`Ctrl+Alt+←/→` 切桌面），
//! 手势解析记在 `TODO.md`。

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::platform::hotkey_map::{self, Binding};
use crate::platform::{self, WindowHandle};

pub const LABEL: &str = "mission";
/// 缩略图默认宽度（逻辑像素）；实际抓图宽度 = 该值 × 卡片宽度比例。
pub const DEFAULT_THUMB_W: u32 = 360;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MissionConfig {
    pub enabled: bool,
    /// 拖动到屏幕边缘多少物理像素内触发吸附
    pub snap_edge: i32,
    pub snap_enabled: bool,
    /// 磁贴之间的缝隙（物理像素）
    pub tile_gap: i32,
    /// 缩略图宽度上限
    pub thumb_width: u32,
    /// 一次最多抓几张缩略图（`PrintWindow` 会短暂阻塞目标线程，别贪多）
    pub thumb_budget: u32,
}

impl Default for MissionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            snap_edge: 8,
            snap_enabled: true,
            tile_gap: 8,
            thumb_width: DEFAULT_THUMB_W,
            thumb_budget: 12,
        }
    }
}

impl MissionConfig {
    pub fn normalized(mut self) -> Self {
        self.snap_edge = self.snap_edge.clamp(2, 32);
        self.tile_gap = self.tile_gap.clamp(0, 32);
        self.thumb_width = self.thumb_width.clamp(120, 960);
        self.thumb_budget = self.thumb_budget.clamp(0, 32);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HotkeyConfig {
    pub enabled: bool,
    pub bindings: Vec<Binding>,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            bindings: hotkey_map::default_bindings(),
        }
    }
}

impl HotkeyConfig {
    /// 丢掉键名解析不了的绑定：一条坏配置不该让整组快捷键失效。
    pub fn usable(&self) -> Vec<Binding> {
        self.bindings
            .iter()
            .filter(|b| hotkey_map::parse_vk(&b.key).is_some())
            .cloned()
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MissionPatch {
    pub snap_edge: Option<i32>,
    pub snap_enabled: Option<bool>,
    pub tile_gap: Option<i32>,
    pub thumb_width: Option<u32>,
    pub thumb_budget: Option<u32>,
    pub hotkeys_enabled: Option<bool>,
}

fn cfg(app: &AppHandle) -> MissionConfig {
    crate::app::config::load(app).mission.normalized()
}

/// 组装给前端的状态。`include_thumb` 为真时才抓缩略图（打开面板才抓，关着不烧 CPU）。
pub fn build_state(app: &AppHandle, include_thumb: bool) -> serde_json::Value {
    let c = cfg(app);
    let wins = platform::mission_list();
    let budget = if include_thumb {
        (c.thumb_budget as usize).min(wins.len())
    } else {
        0
    };
    let mut arr: Vec<serde_json::Value> = Vec::with_capacity(wins.len());
    for (i, w) in wins.iter().enumerate() {
        // 最小化窗口的 PrintWindow 只有空白，前端据 minimized 显示图标+标题
        let thumb = if i < budget && !w.minimized {
            platform::mission_thumb(WindowHandle(w.hwnd), c.thumb_width)
        } else {
            None
        };
        let mut v = serde_json::to_value(w).unwrap_or_default();
        if let Some(obj) = v.as_object_mut() {
            obj.insert("thumb".into(), serde_json::json!(thumb));
        }
        arr.push(v);
    }
    serde_json::json!({
        "windows": arr,
        "config": c,
        "tiles": tiles_catalog(),
        "open": is_open(app),
    })
}

fn tiles_catalog() -> Vec<serde_json::Value> {
    platform::tiles::LAYOUTS
        .iter()
        .map(|(id, name, n)| serde_json::json!({ "id": id, "name": name, "cells": n }))
        .collect()
}

fn is_open(app: &AppHandle) -> bool {
    app.get_webview_window(LABEL)
        .map(|w| w.is_visible().unwrap_or(false))
        .unwrap_or(false)
}

fn emit_state(app: &AppHandle) {
    let _ = app.emit("mission:state", build_state(app, false));
}

/// 打开/关闭调度中心（快捷键、托盘、Dock 都走这里）。
pub fn toggle(app: &AppHandle) {
    let Some(win) = app.get_webview_window(LABEL) else {
        tracing::warn!("调度中心窗口尚未创建");
        return;
    };
    let visible = win.is_visible().unwrap_or(false);
    if visible {
        let _ = win.hide();
        emit_state(app);
        return;
    }
    let _ = win.show();
    let _ = win.set_focus();
    // 打开时才抓缩略图：关着的时候抓是白烧 CPU
    let _ = app.emit("mission:state", build_state(app, true));
}

pub fn close(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.hide();
    }
    emit_state(app);
}

// ───────────────────────── 命令 ─────────────────────────

#[tauri::command]
pub fn part_mission_state(app: AppHandle) -> serde_json::Value {
    build_state(&app, false)
}

/// 前端主动要一次带缩略图的完整状态（打开面板后调用）。
#[tauri::command]
pub fn part_mission_refresh(app: AppHandle) -> serde_json::Value {
    build_state(&app, true)
}

#[tauri::command]
pub fn part_mission_thumb(hwnd: isize, max_w: Option<u32>) -> Option<String> {
    platform::mission_thumb(
        WindowHandle(hwnd),
        max_w.unwrap_or(DEFAULT_THUMB_W).clamp(80, 1920),
    )
}

#[tauri::command]
pub fn part_mission_open(app: AppHandle) -> serde_json::Value {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.show();
        let _ = win.set_focus();
    }
    build_state(&app, true)
}

#[tauri::command]
pub fn part_mission_close(app: AppHandle) {
    close(&app);
}

#[tauri::command]
pub fn part_mission_activate(app: AppHandle, hwnd: isize) {
    if let Err(e) = platform::mission_activate(WindowHandle(hwnd)) {
        tracing::warn!(error = %e, hwnd, "激活窗口失败");
    }
    close(&app);
}

#[tauri::command]
pub fn part_mission_minimize(app: AppHandle, hwnd: isize) -> serde_json::Value {
    let _ = platform::mission_minimize(WindowHandle(hwnd));
    build_state(&app, false)
}

#[tauri::command]
pub fn part_mission_kill(app: AppHandle, hwnd: isize) -> serde_json::Value {
    let _ = platform::mission_close(WindowHandle(hwnd));
    build_state(&app, false)
}

/// 把单个窗口放到指定矩形（卡片拖到格子上时用）。
#[tauri::command]
pub fn part_mission_place(hwnd: isize, x: i32, y: i32, w: i32, h: i32) -> bool {
    platform::snap_free(
        WindowHandle(hwnd),
        platform::snap_geom::Rect::new(x, y, w, h),
    )
    .is_ok()
}

/// 按布局摆放这些窗口。
#[tauri::command]
pub fn part_mission_tiles(app: AppHandle, layout: String, hwnds: Vec<isize>) -> usize {
    let c = cfg(&app);
    let targets: Vec<WindowHandle> = hwnds.into_iter().map(WindowHandle).collect();
    match platform::tiles_apply(&targets, &layout, c.tile_gap) {
        Ok(n) => {
            close(&app);
            n
        }
        Err(e) => {
            tracing::warn!(error = %e, "磁贴布局失败");
            0
        }
    }
}

#[tauri::command]
pub fn part_mission_desktop(app: AppHandle, prev: bool) {
    if let Err(e) = platform::desktop_switch(prev) {
        tracing::warn!(error = %e, "切换虚拟桌面失败");
    }
    let _ = app.emit("mission:desktop", prev);
}

#[tauri::command]
pub fn part_mission_prefs(app: AppHandle, patch: MissionPatch) -> serde_json::Value {
    let mut cfg = crate::app::config::load(&app);
    let m = &mut cfg.mission;
    if let Some(v) = patch.snap_edge {
        m.snap_edge = v;
    }
    if let Some(v) = patch.snap_enabled {
        m.snap_enabled = v;
    }
    if let Some(v) = patch.tile_gap {
        m.tile_gap = v;
    }
    if let Some(v) = patch.thumb_width {
        m.thumb_width = v;
    }
    if let Some(v) = patch.thumb_budget {
        m.thumb_budget = v;
    }
    cfg.mission = cfg.mission.clone().normalized();
    if let Some(v) = patch.hotkeys_enabled {
        cfg.hotkeys.enabled = v;
    }
    if let Err(e) = crate::app::config::save_global(&cfg) {
        tracing::warn!(error = %e, "保存调度中心配置失败");
    }
    build_state(&app, false)
}

// ───────────────────────── T-M4-14 右键菜单 ─────────────────────────

fn current_exe() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default()
}

fn context_state(app: &AppHandle) -> serde_json::Value {
    let cfg = crate::app::config::load(app);
    serde_json::json!({
        "enabled": cfg.context_menu.enabled,
        "registered_exe": cfg.context_menu.registered_exe,
        "current_exe": current_exe(),
        "installed": platform::shellmenu_installed(),
    })
}

#[tauri::command]
pub fn part_context_status(app: AppHandle) -> serde_json::Value {
    context_state(&app)
}

/// 供托盘菜单复用（不经过命令层）。
pub fn install_context_menu(app: &AppHandle) {
    let exe = current_exe();
    let mut cfg = crate::app::config::load(app);
    match platform::shellmenu_install(&exe) {
        Ok(()) => {
            cfg.context_menu.enabled = true;
            cfg.context_menu.registered_exe = Some(exe);
            if let Err(e) = crate::app::config::save_global(&cfg) {
                tracing::warn!(error = %e, "保存右键菜单配置失败");
            }
        }
        Err(e) => tracing::warn!(error = %e, "注册右键菜单失败"),
    }
}

pub fn uninstall_context_menu(app: &AppHandle) {
    let mut cfg = crate::app::config::load(app);
    if let Err(e) = platform::shellmenu_uninstall() {
        tracing::warn!(error = %e, "卸载右键菜单失败");
    }
    cfg.context_menu.enabled = false;
    cfg.context_menu.registered_exe = None;
    if let Err(e) = crate::app::config::save_global(&cfg) {
        tracing::warn!(error = %e, "保存右键菜单配置失败");
    }
}

#[tauri::command]
pub fn part_context_install(app: AppHandle) -> serde_json::Value {
    let exe = current_exe();
    let mut cfg = crate::app::config::load(&app);
    match platform::shellmenu_install(&exe) {
        Ok(()) => {
            cfg.context_menu.enabled = true;
            cfg.context_menu.registered_exe = Some(exe);
            if let Err(e) = crate::app::config::save_global(&cfg) {
                tracing::warn!(error = %e, "保存右键菜单配置失败");
            }
        }
        Err(e) => tracing::warn!(error = %e, "注册右键菜单失败"),
    }
    context_state(&app)
}

#[tauri::command]
pub fn part_context_uninstall(app: AppHandle) -> serde_json::Value {
    let mut cfg = crate::app::config::load(&app);
    if let Err(e) = platform::shellmenu_uninstall() {
        tracing::warn!(error = %e, "卸载右键菜单失败");
    }
    cfg.context_menu.enabled = false;
    cfg.context_menu.registered_exe = None;
    if let Err(e) = crate::app::config::save_global(&cfg) {
        tracing::warn!(error = %e, "保存右键菜单配置失败");
    }
    context_state(&app)
}

// ───────────────────────── 快捷键动作 ─────────────────────────

/// 统一动作入口：热键线程、托盘菜单、前端按钮都调这里。
pub fn handle_action(app: &AppHandle, action: &str) {
    match action {
        "mission_toggle" => toggle(app),
        "desktop_prev" => {
            if let Err(e) = platform::desktop_switch(true) {
                tracing::warn!(error = %e, "切换虚拟桌面失败");
            }
        }
        "desktop_next" => {
            if let Err(e) = platform::desktop_switch(false) {
                tracing::warn!(error = %e, "切换虚拟桌面失败");
            }
        }
        "island_toggle" => toggle_island(app),
        "shelf_focus" => {
            if let Some(win) = app.get_webview_window("island") {
                let _ = win.show();
                let _ = app.emit("island:shelf", true);
            }
        }
        other => tracing::warn!(action = other, "未知快捷键动作"),
    }
}

fn toggle_island(app: &AppHandle) {
    let Some(win) = app.get_webview_window("island") else {
        return;
    };
    let visible = win.is_visible().unwrap_or(false);
    if visible {
        let _ = win.hide();
    } else {
        let _ = win.show();
    }
}

/// 注册全局快捷键。重复调用安全（热键线程只起一次）。
pub fn install_hotkeys(app: &AppHandle) {
    let cfg = crate::app::config::load(app);
    if !cfg.hotkeys.enabled {
        tracing::info!("全局快捷键已关闭");
        return;
    }
    let bindings = cfg.hotkeys.usable();
    if bindings.is_empty() {
        tracing::warn!("没有可用的快捷键绑定");
        return;
    }
    let handle = app.clone();
    let dispatch: hotkey_map::Dispatch = Box::new(move |action: &str| {
        tracing::debug!(action, "全局快捷键触发");
        handle_action(&handle, action);
    });
    match platform::hotkeys_install(&bindings, dispatch) {
        Ok(n) => tracing::info!(count = n, "全局快捷键就绪"),
        Err(e) => tracing::warn!(error = %e, "全局快捷键注册失败"),
    }
}

/// 启用手势/吸附（拖动结束自动吸附）。
pub fn install_snap(app: &AppHandle) {
    if !cfg(app).snap_enabled {
        return;
    }
    if let Err(e) = platform::snap_watch_subscribe() {
        tracing::warn!(error = %e, "窗口吸附订阅失败");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_config_clamps_out_of_range() {
        let c = MissionConfig {
            snap_edge: 999,
            tile_gap: -5,
            thumb_width: 10,
            thumb_budget: 999,
            ..Default::default()
        }
        .normalized();
        assert_eq!(c.snap_edge, 32);
        assert_eq!(c.tile_gap, 0);
        assert_eq!(c.thumb_width, 120);
        assert_eq!(c.thumb_budget, 32);
    }

    #[test]
    fn default_hotkeys_are_all_usable() {
        let h = HotkeyConfig::default();
        assert_eq!(h.usable().len(), h.bindings.len());
    }

    #[test]
    fn unusable_binding_is_dropped_not_fatal() {
        let mut h = HotkeyConfig::default();
        h.bindings.push(Binding::new("mission_toggle", "HyperKey"));
        assert_eq!(h.usable().len(), hotkey_map::default_bindings().len());
    }

    #[test]
    fn tiles_catalog_matches_layout_table() {
        let cat = tiles_catalog();
        assert_eq!(cat.len(), 6);
        assert!(cat.iter().all(|v| v["name"].as_str().is_some()));
    }
}
