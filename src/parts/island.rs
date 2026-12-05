//! 灵动岛（T-M4-01..05）：外壳 / 系统事件 / 通知 / 文件托盘入口 / 展开面板。
//!
//! 分工：
//! - 本模块只管「状态与事件」，不碰窗口（窗口在 `app::orchestrator` 创建）。
//! - 系统事件（音量 / 亮度）由后台线程轮询 `platform::system_level()` 后推进事件流，
//!   媒体播放 / 下载 / 录屏没有稳定系统源，统一走 `part_island_notify` 自建通道。
//! - 事件流是有上限的环形缓冲，重启即清空（通知不需要跨会话持久化）。

use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

/// 事件流上限：太多会撑爆前端列表，也太吵。
pub const MAX_EVENTS: usize = 24;
/// 系统事件轮询间隔（毫秒）。
pub const POLL_MS: u64 = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandParts {
    /// 外壳：关掉等于整岛不显示
    pub shell: bool,
    /// 系统事件（音量/亮度/媒体/下载/计时器/录屏）
    pub system_events: bool,
    /// 通知区
    pub notifications: bool,
    /// 文件托盘入口
    pub file_shelf: bool,
    /// 展开面板
    pub expand_panel: bool,
}

impl Default for IslandParts {
    fn default() -> Self {
        Self {
            shell: true,
            system_events: true,
            notifications: true,
            file_shelf: true,
            expand_panel: true,
        }
    }
}

impl IslandParts {
    /// 五个部分的开关状态（前端渲染开关表用，顺序固定）。
    pub fn as_list(&self) -> Vec<(String, bool)> {
        [
            ("shell", self.shell),
            ("system_events", self.system_events),
            ("notifications", self.notifications),
            ("file_shelf", self.file_shelf),
            ("expand_panel", self.expand_panel),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }

    /// 设置单个部分；未知名字返回 `false` 表示没改。
    pub fn set(&mut self, name: &str, value: bool) -> bool {
        match name {
            "shell" => self.shell = value,
            "system_events" => self.system_events = value,
            "notifications" => self.notifications = value,
            "file_shelf" => self.file_shelf = value,
            "expand_panel" => self.expand_panel = value,
            _ => return false,
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandMode {
    Idle,
    Compact,
    Expanded,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandConfig {
    pub enabled: bool,
    pub parts: IslandParts,
    /// 折叠态宽高（T-M4-01 胶囊）
    pub collapsed_width: u32,
    pub collapsed_height: u32,
    /// 展开态宽高（T-M4-03）
    pub expanded_width: u32,
    pub expanded_height: u32,
    /// 悬停多久后展开（ms，T-M4-03 可配）
    pub hover_delay: u32,
    /// 移开多久后收起（ms）
    pub collapse_delay: u32,
    /// 展开/收起动画时长（ms）
    pub duration_ms: u32,
    /// 距屏幕顶部的偏移
    pub top_offset: u32,
}

impl Default for IslandConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            parts: IslandParts::default(),
            collapsed_width: 220,
            collapsed_height: 32,
            expanded_width: 460,
            expanded_height: 260,
            hover_delay: 120,
            collapse_delay: 480,
            duration_ms: 260,
            top_offset: 4,
        }
    }
}

impl IslandConfig {
    /// 尺寸与时长夹到合理区间：胶囊太窄放不下图标，展开太大挡住桌面。
    pub fn normalized(mut self) -> Self {
        self.collapsed_width = self.collapsed_width.clamp(120, 480);
        self.collapsed_height = self.collapsed_height.clamp(24, 48);
        self.expanded_width = self.expanded_width.clamp(320, 900);
        self.expanded_height = self.expanded_height.clamp(160, 640);
        self.hover_delay = self.hover_delay.min(2000);
        self.collapse_delay = self.collapse_delay.min(3000);
        self.duration_ms = self.duration_ms.clamp(80, 800);
        self.top_offset = self.top_offset.min(200);
        self
    }

    /// 外壳关闭时窗口应隐藏。
    pub fn visible(&self) -> bool {
        self.enabled && self.parts.shell
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IslandEvent {
    pub id: u64,
    /// volume | brightness | media | download | timer | recording | notification
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
    /// 0.0–1.0，进度类事件才有
    #[serde(default)]
    pub progress: Option<f32>,
    /// Unix 毫秒
    pub ts: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IslandState {
    pub enabled: bool,
    pub parts: IslandParts,
    pub parts_list: Vec<(String, bool)>,
    /// idle | compact | expanded
    pub mode: String,
    pub collapsed_width: u32,
    pub collapsed_height: u32,
    pub expanded_width: u32,
    pub expanded_height: u32,
    pub duration_ms: u32,
    pub hover_delay: u32,
    pub collapse_delay: u32,
    pub top_offset: u32,
    pub events: Vec<IslandEvent>,
    pub volume: Option<VolumeView>,
    pub brightness: Option<u32>,
    pub now: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VolumeView {
    /// 0–100
    pub level: u32,
    pub muted: bool,
}

/// 音量文案：静音优先，其次百分比。抽成函数便于单测。
pub fn volume_text(level: f32, muted: bool) -> String {
    if muted {
        "已静音".into()
    } else {
        format!("{}%", (level.clamp(0.0, 1.0) * 100.0).round() as u32)
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

static SEQ: AtomicU64 = AtomicU64::new(1);
static EVENTS: Mutex<Vec<IslandEvent>> = Mutex::new(Vec::new());

/// 推入一条事件（超出上限丢最旧的），返回完整列表。
pub fn push_event(
    kind: &str,
    title: &str,
    detail: &str,
    progress: Option<f32>,
) -> Vec<IslandEvent> {
    let ev = IslandEvent {
        id: SEQ.fetch_add(1, Ordering::Relaxed),
        kind: kind.into(),
        title: title.into(),
        detail: detail.into(),
        progress: progress.map(|p| p.clamp(0.0, 1.0)),
        ts: now_ms(),
    };
    let mut buf = EVENTS.lock();
    buf.push(ev);
    if buf.len() > MAX_EVENTS {
        let drop_n = buf.len() - MAX_EVENTS;
        buf.drain(0..drop_n);
    }
    buf.clone()
}

pub fn events() -> Vec<IslandEvent> {
    EVENTS.lock().clone()
}

pub fn clear_events() {
    EVENTS.lock().clear();
}

/// 组装给前端的完整状态。
pub fn build_state(cfg: &IslandConfig) -> IslandState {
    let clock = crate::platform::clock().now();
    let volume = crate::platform::system_level()
        .volume()
        .map(|(level, muted)| VolumeView {
            level: (level.clamp(0.0, 1.0) * 100.0).round() as u32,
            muted,
        });
    IslandState {
        enabled: cfg.enabled,
        parts: cfg.parts.clone(),
        parts_list: cfg.parts.as_list(),
        mode: if cfg.visible() { "compact" } else { "idle" }.into(),
        collapsed_width: cfg.collapsed_width,
        collapsed_height: cfg.collapsed_height,
        expanded_width: cfg.expanded_width,
        expanded_height: cfg.expanded_height,
        duration_ms: cfg.duration_ms,
        hover_delay: cfg.hover_delay,
        collapse_delay: cfg.collapse_delay,
        top_offset: cfg.top_offset,
        events: events(),
        volume,
        brightness: crate::platform::system_level().brightness(),
        now: format!("{:02}:{:02}", clock.hour, clock.minute),
    }
}

// ── 命令 ────────────────────────────────────────────────────────────────

pub fn cfg() -> IslandConfig {
    crate::app::config::load_global().island.normalized()
}

fn state_json() -> Result<String, String> {
    serde_json::to_string(&build_state(&cfg())).map_err(|e| format!("序列化灵动岛状态失败：{e}"))
}

#[tauri::command]
pub fn part_island_state() -> Result<String, String> {
    state_json()
}

/// 五个部分开关（T-M4-02）。`part` 为 None 时整体替换开关表。
#[tauri::command]
pub fn part_island_parts(
    app: tauri::AppHandle,
    part: Option<String>,
    enabled: Option<bool>,
    parts: Option<IslandParts>,
) -> Result<String, String> {
    use tauri::Manager;
    let mut c = crate::app::config::load_global();
    if let Some(p) = parts {
        c.island.parts = p;
    }
    if let (Some(name), Some(v)) = (part, enabled) {
        if !c.island.parts.set(&name, v) {
            return Err(format!("未知的灵动岛部分：{name}"));
        }
    }
    c.island = c.island.clone().normalized();
    let visible = c.island.visible();
    crate::app::config::save_global(&c)?;

    // 外壳关掉就把窗口藏起来，否则会留一个空的黑胶囊在屏幕顶上
    if let Some(w) = app.get_webview_window("island") {
        let _ = if visible { w.show() } else { w.hide() };
    }
    state_json()
}

/// 几何与动画参数的补丁（T-M4-01 / T-M4-03）。
///
/// 用结构体而不是 8 个 `Option` 参数：clippy 的 `too_many_arguments` 不是形式主义，
/// 8 个同名同类型的可选参数太容易在调用处错位。
#[derive(Debug, Clone, Default, Deserialize)]
pub struct IslandPatch {
    pub collapsed_width: Option<u32>,
    pub collapsed_height: Option<u32>,
    pub expanded_width: Option<u32>,
    pub expanded_height: Option<u32>,
    pub hover_delay: Option<u32>,
    pub collapse_delay: Option<u32>,
    pub duration_ms: Option<u32>,
    pub top_offset: Option<u32>,
}

#[tauri::command]
pub fn part_island_prefs(patch: IslandPatch) -> Result<String, String> {
    let mut c = crate::app::config::load_global();
    if let Some(v) = patch.collapsed_width {
        c.island.collapsed_width = v;
    }
    if let Some(v) = patch.collapsed_height {
        c.island.collapsed_height = v;
    }
    if let Some(v) = patch.expanded_width {
        c.island.expanded_width = v;
    }
    if let Some(v) = patch.expanded_height {
        c.island.expanded_height = v;
    }
    if let Some(v) = patch.hover_delay {
        c.island.hover_delay = v;
    }
    if let Some(v) = patch.collapse_delay {
        c.island.collapse_delay = v;
    }
    if let Some(v) = patch.duration_ms {
        c.island.duration_ms = v;
    }
    if let Some(v) = patch.top_offset {
        c.island.top_offset = v;
    }
    c.island = c.island.normalized();
    crate::app::config::save_global(&c)?;
    state_json()
}

/// 展开 / 收起时改窗口尺寸并保持顶部居中（T-M4-01 / T-M4-03）。
///
/// 前端用这个而不是 CSS 撑开：窗口是固定尺寸的，overflow 之外的区域根本收不到鼠标，
/// 必须让 HWND 真的变大。
#[tauri::command]
pub fn part_island_resize(app: tauri::AppHandle, expanded: bool) -> Result<String, String> {
    #[cfg(windows)]
    {
        use tauri::Manager;
        let ic = cfg();
        let Some(w) = app.get_webview_window("island") else {
            return state_json();
        };
        let (sw, _sh, scale) = crate::platform::win32::window_mgmt::primary_screen_logical()
            .map_err(|e| format!("取屏幕尺寸失败：{e}"))?;
        let (ww, hh) = if expanded {
            (ic.expanded_width as f64, ic.expanded_height as f64)
        } else {
            (ic.collapsed_width as f64, ic.collapsed_height as f64)
        };
        let hwnd = w.hwnd().map_err(|e| format!("取窗口句柄失败：{e}"))?;
        crate::platform::win32::window_mgmt::place_top_center(
            crate::platform::WindowHandle(hwnd.0 as isize),
            ic.top_offset as f64,
            ww,
            hh,
            sw,
            scale,
        )
        .map_err(|e| format!("调整灵动岛窗口失败：{e}"))?;
    }
    #[cfg(not(windows))]
    let _ = (app, expanded);
    state_json()
}

/// 外部推送一条事件（T-M4-04 的下载/录屏、T-M4-05 的通知都走这里）。
#[tauri::command]
pub fn part_island_notify(
    app: tauri::AppHandle,
    kind: String,
    title: String,
    detail: Option<String>,
    progress: Option<f32>,
) -> Result<String, String> {
    use tauri::Emitter;
    let list = push_event(&kind, &title, detail.as_deref().unwrap_or(""), progress);
    if let Some(last) = list.last() {
        let _ = app.emit("island:event", last);
    }
    state_json()
}

#[tauri::command]
pub fn part_island_events() -> Result<String, String> {
    serde_json::to_string(&events()).map_err(|e| format!("序列化事件失败：{e}"))
}

#[tauri::command]
pub fn part_island_clear_events() -> Result<String, String> {
    clear_events();
    state_json()
}

/// 计时器（T-M4-04）：倒计时期间每秒推一条 `island:timer`，结束后落一条事件。
///
/// 返回一个句柄字符串只是为了告诉前端「已启动」；取消靠 `part_island_timer_cancel`。
#[tauri::command]
pub fn part_island_timer(app: tauri::AppHandle, seconds: u32, label: Option<String>) -> String {
    use tauri::{Emitter, Manager};
    let total = seconds.clamp(1, 24 * 3600);
    let label = label.unwrap_or_else(|| "计时器".into());
    std::thread::spawn(move || {
        let mut left = total;
        loop {
            if app.get_webview_window("island").is_none() {
                break;
            }
            let _ = app.emit(
                "island:timer",
                serde_json::json!({ "label": label, "left": left, "total": total }),
            );
            if left == 0 {
                push_event("timer", &label, "计时结束", None);
                let _ = app.emit("island:event", events().last().cloned());
                break;
            }
            std::thread::sleep(std::time::Duration::from_secs(1));
            left -= 1;
        }
    });
    format!("timer:{total}")
}

/// T-M4-04：音量 / 亮度变化的轮询线程。
///
/// 系统没有「音量变了」的公开回调（`IAudioEndpointVolumeCallback` 只在进程内注册且
/// 设备独占时失效），500ms 轮询一次标量比注册回调稳。
pub fn spawn_system_watch(app: tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    std::thread::spawn(move || {
        let mut last_vol: Option<(f32, bool)> = None;
        let mut last_bright: Option<u32> = None;
        loop {
            if app.get_webview_window("island").is_none() {
                break;
            }
            if !cfg().parts.system_events {
                std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
                continue;
            }
            if let Some((level, muted)) = crate::platform::system_level().volume() {
                let changed = match last_vol {
                    None => false,
                    Some((l, m)) => m != muted || (level - l).abs() > 0.01,
                };
                if changed {
                    let list = push_event("volume", "音量", &volume_text(level, muted), None);
                    if let Some(last) = list.last() {
                        let _ = app.emit("island:event", last);
                    }
                }
                last_vol = Some((level, muted));
            }
            if let Some(b) = crate::platform::system_level().brightness() {
                if let Some(prev) = last_bright {
                    if prev != b {
                        let list = push_event("brightness", "亮度", &format!("{b}%"), None);
                        if let Some(last) = list.last() {
                            let _ = app.emit("island:event", last);
                        }
                    }
                }
                last_bright = Some(b);
            }
            std::thread::sleep(std::time::Duration::from_millis(POLL_MS));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 事件缓冲是全局静态，多个测试并行会互相清空 → 用一把锁串行化。
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock() -> parking_lot::MutexGuard<'static, ()> {
        TEST_LOCK.lock()
    }

    #[test]
    fn parts_set_rejects_unknown_name() {
        let mut p = IslandParts::default();
        assert!(p.set("shell", false));
        assert!(!p.shell);
        assert!(!p.set("nope", true));
    }

    #[test]
    fn parts_list_is_five_and_ordered() {
        let list = IslandParts::default().as_list();
        assert_eq!(list.len(), 5);
        assert_eq!(list[0].0, "shell");
        assert_eq!(list[4].0, "expand_panel");
    }

    #[test]
    fn config_normalized_clamps_sizes() {
        let c = IslandConfig {
            collapsed_width: 10,
            collapsed_height: 999,
            expanded_width: 10,
            expanded_height: 9999,
            duration_ms: 5000,
            ..Default::default()
        }
        .normalized();
        assert_eq!(c.collapsed_width, 120);
        assert_eq!(c.collapsed_height, 48);
        assert_eq!(c.expanded_width, 320);
        assert_eq!(c.expanded_height, 640);
        assert_eq!(c.duration_ms, 800);
    }

    #[test]
    fn shell_off_hides_window() {
        let mut c = IslandConfig::default();
        assert!(c.visible());
        c.parts.shell = false;
        assert!(!c.visible());
        c.parts.shell = true;
        c.enabled = false;
        assert!(!c.visible());
    }

    #[test]
    fn volume_text_prefers_mute() {
        assert_eq!(volume_text(0.42, false), "42%");
        assert_eq!(volume_text(0.42, true), "已静音");
        assert_eq!(volume_text(1.7, false), "100%");
    }

    #[test]
    fn event_buffer_is_capped_and_ordered() {
        let _g = lock();
        clear_events();
        for i in 0..(MAX_EVENTS + 8) {
            push_event("notification", &format!("n{i}"), "", None);
        }
        let list = events();
        assert_eq!(list.len(), MAX_EVENTS);
        // 丢的是最旧的：最后一条一定是最后推入的
        assert_eq!(list.last().unwrap().title, format!("n{}", MAX_EVENTS + 7));
        // id 单调递增
        let ids: Vec<u64> = list.iter().map(|e| e.id).collect();
        assert!(ids.windows(2).all(|w| w[0] < w[1]));
        clear_events();
        assert!(events().is_empty());
    }

    #[test]
    fn progress_is_clamped() {
        let _g = lock();
        clear_events();
        push_event("download", "d", "", Some(2.5));
        push_event("download", "d2", "", Some(-1.0));
        let list = events();
        assert_eq!(list[0].progress, Some(1.0));
        assert_eq!(list[1].progress, Some(0.0));
        clear_events();
    }

    // ── 纯逻辑补充测试（T-M8-04）────────────────────

    #[test]
    fn volume_text_shows_percentage_when_unmuted() {
        assert_eq!(volume_text(0.0, false), "0%");
        assert_eq!(volume_text(0.5, false), "50%");
        assert_eq!(volume_text(1.0, false), "100%");
    }

    #[test]
    fn volume_text_zero_muted_is_always_mute() {
        assert_eq!(volume_text(0.0, true), "已静音");
    }

    #[test]
    fn event_buffer_capped_at_24() {
        let _g = lock();
        clear_events();
        for _i in 0..30 {
            push_event("n", "any_title", "", None);
        }
        let list = events();
        assert_eq!(list.len(), 24, "事件缓冲上限 24");
        // 环形缓冲区：最旧的 6 条被丢弃，保留最后 24 条
        // ID 是递增的 u64（全局 SEQ），丢弃前 6 条后剩余 [last-23..last]
        assert_eq!(list[23].id - list[0].id, 23); // 相邻事件 ID 差 1
    }

    #[test]
    fn event_buffer_preserves_order() {
        let _g = lock();
        clear_events();
        push_event("a", "id1", "", None);
        push_event("b", "id2", "", None);
        push_event("a", "id3", "", None); // 同 kind 不会覆盖，只是追加
        let list = events();
        assert_eq!(list.len(), 3);
        // ID 是递增的 u64，按时间排序；title 字段存储传入的字符串
        assert_eq!(list[0].id + 1, list[1].id); // 相邻事件 ID 差 1
        assert_eq!(list[1].id + 1, list[2].id);
        assert_eq!(list[0].title, "id1");
        assert_eq!(list[1].title, "id2");
        assert_eq!(list[2].title, "id3");
    }

    #[test]
    fn config_normalized_clamp_sizes_bounds() {
        let c = IslandConfig {
            collapsed_width: 5,
            collapsed_height: 5,
            expanded_width: 2000,
            expanded_height: 1000,
            ..Default::default()
        };
        let c = c.normalized(); // 调用 normalization 夹到合理区间
        assert!(c.collapsed_width >= 120, "collapsed_width 下限 120");
        assert!(c.collapsed_width <= 480, "collapsed_width 上限 480");
        assert!(c.expanded_width <= 900, "expanded_width 上限 900");
    }

    #[test]
    fn config_visible_returns_enabled_and_shell() {
        let mut c = IslandConfig::default();
        assert!(c.visible());
        c.enabled = false;
        assert!(!c.visible());
        c.enabled = true;
        c.parts.shell = false;
        assert!(!c.visible());
    }

    #[test]
    fn config_default_sizes_are_reasonable() {
        let c = IslandConfig::default();
        let c = c.normalized();
        assert!(c.collapsed_width >= 120);
        assert!(c.expanded_width <= 900);
        assert!(c.duration_ms > 0);
    }

    #[test]
    fn config_expand_collapse_delays() {
        let c = IslandConfig::default();
        assert!(c.hover_delay > 0);
        assert!(c.collapse_delay > 0);
    }
}
