//! 壁纸引擎（M5）：四类壁纸的门面、生命周期与配置持久化。
//!
//! **渲染方案**（手册 §4.6 的「先 A 后 B」）：壁纸窗口就是一个 WebView，
//! 图片走 `<img>`、视频走 `<video>`、网页走 `<iframe>`、场景走 Canvas。
//! 这样硬件解码交给 Chromium，四类共用一条渲染管线；
//! 只有当 4K 视频实测掉帧或 CPU 超预算时，才对高分辨率单独降级到
//! 「D3D11 + Media Foundation 原生渲染」（`renderer_video` 里留了接口位）。
//!
//! 后端职责只有四件：配置模型、每屏槽位、播放列表调度、全屏暂停信号。

pub mod playlist;
pub mod renderer_image;
pub mod renderer_scene;
pub mod renderer_video;
pub mod renderer_web;
pub mod scheduler;

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

/// 每屏一份配置，最多记 4 屏（超过就复用到最后一块）。
pub const MAX_SLOTS: usize = 4;

/// 四类壁纸（D-05）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperKind {
    Image,
    Video,
    Web,
    Scene,
}

impl WallpaperKind {
    /// 由文件扩展名推断类型；无法判定时按静态图处理。
    pub fn detect(path: &str) -> Self {
        let lower = path.to_ascii_lowercase();
        let ext = lower.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
        match ext {
            "mp4" | "webm" | "mkv" | "mov" => Self::Video,
            "html" | "htm" => Self::Web,
            "scene" | "json" => Self::Scene,
            "jpg" | "jpeg" | "png" | "webp" | "avif" | "bmp" | "gif" => Self::Image,
            _ => {
                // URL 里没有扩展名：http(s) 一律按网页处理
                if lower.starts_with("http://") || lower.starts_with("https://") {
                    Self::Web
                } else {
                    Self::Image
                }
            }
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Image => "image",
            Self::Video => "video",
            Self::Web => "web",
            Self::Scene => "scene",
        }
    }
}

/// 静态图的四种填充模式（T-M5-02）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FillMode {
    /// 等比铺满，裁掉溢出（默认，最像 macOS）
    #[default]
    Cover,
    /// 等比完整显示，留黑边
    Contain,
    /// 拉伸填满，变形
    Stretch,
    /// 原始尺寸平铺
    Tile,
    /// 原始尺寸居中，不重复（§6.5.2 的第五种）
    Center,
}

/// 单屏壁纸配置。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperConfig {
    pub kind: WallpaperKind,
    /// 文件路径或 URL；空串表示「无壁纸」
    pub source: String,
    pub fill: FillMode,
    /// 15 / 30 / 60（R-DES-12）
    pub fps: u32,
    pub muted: bool,
    /// 0.0–1.0
    pub volume: f32,
    pub looping: bool,
    /// 网页壁纸是否接收鼠标位置（T-M5-06）
    pub web_input: bool,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            kind: WallpaperKind::Image,
            source: String::new(),
            fill: FillMode::Cover,
            fps: 30,
            muted: true,
            volume: 0.0,
            looping: true,
            web_input: false,
        }
    }
}

impl WallpaperConfig {
    pub fn normalized(mut self) -> Self {
        if !scheduler::FPS_CHOICES.contains(&self.fps) {
            self.fps = 30;
        }
        self.volume = self.volume.clamp(0.0, 1.0);
        if self.muted {
            self.volume = 0.0;
        }
        if !self.source.trim().is_empty() {
            self.kind = WallpaperKind::detect(&self.source);
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.source.trim().is_empty()
    }

    /// 路径类壁纸要求文件存在；URL 类只要 scheme 合法。
    pub fn source_ok(&self) -> bool {
        if self.is_empty() {
            return false;
        }
        let s = self.source.trim();
        if s.starts_with("http://") || s.starts_with("https://") || s.starts_with("file://") {
            return true;
        }
        std::path::Path::new(s).exists()
    }
}

/// 一屏 = 一个槽位。`monitor` 为显示器名（Tauri 的 `Monitor::name`），
/// 空串是「默认槽位」，所有没单独配置的屏幕都用它。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EngineSlot {
    pub monitor: String,
    pub config: WallpaperConfig,
}

#[derive(Debug, Default, Clone)]
pub struct EngineState {
    pub slots: Vec<EngineSlot>,
    /// 用户手动暂停（不会被全屏退出覆盖）
    pub user_paused: bool,
    pub fullscreen: bool,
}

static ENGINE: Mutex<Option<EngineState>> = Mutex::new(None);

/// 落盘部分（T-M5-01「配置持久化」）。
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WallpaperPersist {
    pub slots: Vec<EngineSlot>,
    pub playlist: playlist::Playlist,
}

/// 把当前槽位写回配置。只在真的变了才写盘（切壁纸会连发多帧状态）。
fn persist() {
    let slots = with_state(|st| st.slots.clone());
    let mut cfg = crate::app::config::load_global();
    if cfg.wallpaper.slots == slots {
        return;
    }
    cfg.wallpaper.slots = slots;
    if let Err(e) = crate::app::config::save_global(&cfg) {
        tracing::warn!(error = %e, "保存壁纸配置失败");
    }
}

/// 启动时恢复上次的壁纸与播放列表（lifecycle 末尾调用）。
pub fn restore(app: &AppHandle) {
    let cfg = crate::app::config::load_global();
    let saved = cfg.wallpaper.clone();
    playlist::set_quiet(saved.playlist.clone());
    for slot in &saved.slots {
        if !slot.config.source_ok() {
            tracing::warn!(source = %slot.config.source, "壁纸源已不存在，跳过恢复");
            continue;
        }
        with_state(|st| {
            if let Some(existing) = st.slots.iter_mut().find(|s| s.monitor == slot.monitor) {
                existing.config = slot.config.clone();
            } else if st.slots.len() < MAX_SLOTS {
                st.slots.push(slot.clone());
            }
        });
        let _ = app.emit(
            "wp:load",
            serde_json::json!({ "monitor": slot.monitor, "config": slot.config }),
        );
    }
    if saved.playlist.enabled {
        playlist::start(app);
    }
    if !saved.slots.is_empty() {
        emit_state(app);
    }
}

fn with_state<R>(f: impl FnOnce(&mut EngineState) -> R) -> R {
    let mut guard = ENGINE.lock().unwrap_or_else(|e| e.into_inner());
    let st = guard.get_or_insert_with(EngineState::default);
    f(st)
}

/// 给前端的状态（含显示器列表与播放列表运行态）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperState {
    pub slots: Vec<EngineSlot>,
    pub paused: bool,
    pub fullscreen: bool,
    pub monitors: Vec<MonitorView>,
    pub primary: String,
    pub playlist: playlist::Playlist,
    pub playlist_running: bool,
    /// 停播原因（`fullscreen` / `user` / `battery`），`None` = 正在播
    pub pause_reason: Option<String>,
    /// 电源状态，前端用来显示「电池供电，已降到 15fps」这类提示
    pub power: PowerView,
    /// 每屏的实际播放参数
    pub playback: Vec<PlaybackView>,
}

/// 电源状态视图（§6.5.3）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PowerView {
    pub on_battery: bool,
    pub battery_percent: Option<i32>,
}

/// 某一块屏的实际播放参数。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackView {
    pub monitor: String,
    /// 实际出帧率，0 = 不出帧
    pub fps: u32,
    /// 是否播动画（副屏恒 false，显示静态首帧）
    pub animate: bool,
    /// 因分辨率被动降帧（4K + 60 → 30）
    pub capped_by_resolution: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorView {
    pub id: String,
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    pub primary: bool,
}

/// 枚举显示器。用 Tauri 的 `available_monitors`，不自己调 `EnumDisplayMonitors`：
/// 它已经处理了物理/逻辑尺寸与 DPI 缩放，而且名字与前端 `window.screen` 无关不会混淆。
pub fn monitors(app: &AppHandle) -> Vec<MonitorView> {
    let primary_name: Option<String> = app
        .primary_monitor()
        .ok()
        .flatten()
        .and_then(|m| m.name().cloned());
    let list = app.available_monitors().unwrap_or_default();
    list.iter()
        .enumerate()
        .map(|(i, m)| {
            let name: String = m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("DISPLAY{}", i + 1));
            MonitorView {
                primary: match (&primary_name, m.name()) {
                    (Some(p), Some(n)) => p == n,
                    _ => i == 0,
                },
                id: name,
                width: m.size().width,
                height: m.size().height,
                x: m.position().x,
                y: m.position().y,
                scale: m.scale_factor(),
            }
        })
        .collect()
}

pub fn primary_monitor_id(app: &AppHandle) -> String {
    monitors(app)
        .into_iter()
        .find(|m| m.primary)
        .map(|m| m.id)
        .unwrap_or_default()
}

pub fn build_state(app: &AppHandle) -> WallpaperState {
    let (slots, user_paused, fullscreen) =
        with_state(|st| (st.slots.clone(), st.user_paused, st.fullscreen));

    // §6.5.3：电源状态参与决策。快照失败按「交流电」处理——
    // 宁可多耗一点电，也不要因为读不到电池就让用户的动态壁纸停掉。
    let snap = crate::platform::sysinfo().snapshot().unwrap_or_default();
    let power = scheduler::PowerState {
        on_battery: snap.battery_percent.is_some() && !snap.battery_charging,
        battery_percent: snap.battery_percent,
    };
    // 用户手动暂停 > 游戏模式 > 全屏 > 低电量（§6.5.3 + §6.9）
    let pause = scheduler::pause_reason_with_game(
        fullscreen,
        user_paused,
        &power,
        crate::app::game_mode::is_on(),
    );

    let mons = monitors(app);
    let primary = mons
        .iter()
        .find(|m| m.primary)
        .map(|m| m.id.clone())
        .unwrap_or_default();

    let playback: Vec<PlaybackView> = mons
        .iter()
        .map(|m| {
            let cfg = slots
                .iter()
                .find(|s| s.monitor == m.id)
                .or_else(|| slots.iter().find(|s| s.monitor.is_empty()))
                .map(|s| s.config.clone())
                .unwrap_or_default();
            let (fps_capped, capped_by_resolution) =
                scheduler::cap_for_resolution(cfg.fps, m.width, m.height);
            let animate = scheduler::should_animate_on(&m.id, &primary, pause);
            PlaybackView {
                monitor: m.id.clone(),
                fps: if animate {
                    if pause.is_some() {
                        0
                    } else {
                        scheduler::effective_fps_power(fps_capped, fullscreen, user_paused, &power)
                    }
                } else {
                    0
                },
                animate,
                capped_by_resolution,
            }
        })
        .collect();

    WallpaperState {
        slots,
        paused: pause.is_some(),
        fullscreen,
        monitors: mons,
        primary,
        playlist: playlist::get(),
        playlist_running: playlist::is_running(),
        pause_reason: pause.map(|r| r.as_str().to_string()),
        power: PowerView {
            on_battery: power.on_battery,
            battery_percent: power.battery_percent,
        },
        playback,
    }
}

fn emit_state(app: &AppHandle) {
    let _ = app.emit("wp:state", build_state(app));
}

/// 写入某屏配置（空 monitor = 默认槽位），并广播 `wp:load`。
pub fn set_config(
    app: &AppHandle,
    monitor: &str,
    cfg: WallpaperConfig,
) -> Result<WallpaperConfig, String> {
    let cfg = cfg.normalized();
    if !cfg.source_ok() {
        return Err(format!("壁纸源不存在：{}", cfg.source));
    }
    with_state(|st| {
        if let Some(slot) = st.slots.iter_mut().find(|s| s.monitor == monitor) {
            slot.config = cfg.clone();
        } else if st.slots.len() < MAX_SLOTS {
            st.slots.push(EngineSlot {
                monitor: monitor.to_string(),
                config: cfg.clone(),
            });
        } else {
            // 槽位满了：覆盖最后一块，避免无限增长
            if let Some(last) = st.slots.last_mut() {
                last.monitor = monitor.to_string();
                last.config = cfg.clone();
            }
        }
        st.user_paused = false;
    });
    let _ = app.emit(
        "wp:load",
        serde_json::json!({ "monitor": monitor, "config": cfg }),
    );
    persist();
    emit_state(app);
    Ok(cfg)
}

pub fn clear_slot(app: &AppHandle, monitor: &str) {
    with_state(|st| st.slots.retain(|s| s.monitor != monitor));
    let _ = app.emit("wp:clear", serde_json::json!({ "monitor": monitor }));
    persist();
    emit_state(app);
}

pub fn stop(app: &AppHandle) {
    with_state(|st| {
        st.slots.clear();
        st.user_paused = false;
    });
    let _ = app.emit("wp:stop", ());
    persist();
    emit_state(app);
}

/// R-DES-13：用户手动暂停。`paused` 同时决定前端是否停掉 `<video>`/Canvas 的 RAF。
pub fn set_paused(app: &AppHandle, paused: bool) {
    let effective = with_state(|st| {
        st.user_paused = paused;
        scheduler::should_pause(st.fullscreen, st.user_paused)
    });
    let _ = app.emit("wp:pause", effective);
    emit_state(app);
}

/// 全屏变化 → 自动暂停/恢复。**不动 `user_paused`**，
/// 这样「用户先手动暂停，再进全屏再退出」仍然是暂停态。
pub fn set_fullscreen(app: &AppHandle, fullscreen: bool) {
    let effective = with_state(|st| {
        st.fullscreen = fullscreen;
        scheduler::should_pause(st.fullscreen, st.user_paused)
    });
    let _ = app.emit("wp:fullscreen", fullscreen);
    let _ = app.emit("wp:pause", effective);
    emit_state(app);
}

/// 订阅全屏事件（T-M5 收尾 / R-DES-12）。失败只 WARN：全屏不暂停只是费电，不是故障。
pub fn spawn_fullscreen_watch(app: AppHandle) {
    let handle = app.clone();
    let r = crate::platform::fullscreen_watch().subscribe(Box::new(move |fs| {
        set_fullscreen(&handle, fs);
    }));
    if let Err(e) = r {
        tracing::warn!(error = %e, "壁纸全屏检测订阅失败，全屏时不会自动暂停");
    }
}

/// 改当前配置的某一项（填充/帧率/静音/音量/循环/网页输入），不动 source。
pub fn apply_patch(app: &AppHandle, monitor: &str, patch: ConfigPatch) -> WallpaperState {
    with_state(|st| {
        let idx = st
            .slots
            .iter()
            .position(|s| s.monitor == monitor)
            .or_else(|| st.slots.iter().position(|s| s.monitor.is_empty()))
            .or(if st.slots.is_empty() { None } else { Some(0) });
        if let Some(i) = idx {
            let slot = &mut st.slots[i];
            slot.config = patch.merged(slot.config.clone()).normalized();
        }
    });
    persist();
    let state = build_state(app);
    let _ = app.emit("wp:state", state.clone());
    state
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigPatch {
    pub fill: Option<FillMode>,
    pub fps: Option<u32>,
    pub muted: Option<bool>,
    pub volume: Option<f32>,
    pub looping: Option<bool>,
    pub web_input: Option<bool>,
}

impl ConfigPatch {
    /// 只覆盖 `Some` 的字段。纯逻辑，方便单测（不碰全局状态）。
    pub fn merged(self, mut base: WallpaperConfig) -> WallpaperConfig {
        if let Some(v) = self.fill {
            base.fill = v;
        }
        if let Some(v) = self.fps {
            base.fps = v;
        }
        if let Some(v) = self.muted {
            base.muted = v;
        }
        if let Some(v) = self.volume {
            base.volume = v;
        }
        if let Some(v) = self.looping {
            base.looping = v;
        }
        if let Some(v) = self.web_input {
            base.web_input = v;
        }
        base
    }
}

// ───────────────────────── 命令 ─────────────────────────

#[tauri::command]
pub fn wp_state(app: AppHandle) -> WallpaperState {
    build_state(&app)
}

#[tauri::command]
pub fn wp_monitors(app: AppHandle) -> Vec<MonitorView> {
    monitors(&app)
}

#[tauri::command]
pub fn wp_set(
    app: AppHandle,
    monitor: Option<String>,
    config: WallpaperConfig,
) -> Result<WallpaperState, String> {
    let m = monitor.unwrap_or_default();
    set_config(&app, &m, config)?;
    Ok(build_state(&app))
}

#[tauri::command]
pub fn wp_clear(app: AppHandle, monitor: Option<String>) -> WallpaperState {
    clear_slot(&app, &monitor.unwrap_or_default());
    build_state(&app)
}

#[tauri::command]
pub fn wp_stop(app: AppHandle) -> WallpaperState {
    stop(&app);
    build_state(&app)
}

#[tauri::command]
pub fn wp_pause(app: AppHandle, paused: bool) -> WallpaperState {
    set_paused(&app, paused);
    build_state(&app)
}

#[tauri::command]
pub fn wp_patch(app: AppHandle, monitor: Option<String>, patch: ConfigPatch) -> WallpaperState {
    apply_patch(&app, &monitor.unwrap_or_default(), patch)
}

/// 选一个壁纸文件（T-M5-02/03/05/07 的入口）。
#[tauri::command]
pub fn wp_pick() -> Option<String> {
    let picked = crate::platform::file_dialog()
        .pick_file(
            "选择壁纸（图片 / 视频 / 网页 / 场景）",
            &[
                ("壁纸", "*.jpg;*.jpeg;*.png;*.webp;*.avif;*.bmp;*.gif;*.mp4;*.webm;*.mkv;*.mov;*.html;*.htm;*.scene;*.json"),
                ("图片", "*.jpg;*.jpeg;*.png;*.webp;*.avif;*.bmp;*.gif"),
                ("视频", "*.mp4;*.webm;*.mkv;*.mov"),
                ("网页", "*.html;*.htm"),
                ("场景", "*.scene;*.json"),
                ("全部", "*.*"),
            ],
        )
        .ok()
        .flatten();
    picked.map(|p| p.to_string_lossy().to_string())
}

// ── 场景壁纸（T-M5-07/08）──

/// 取内置示例场景（前端「加载示例」按钮）。
#[tauri::command]
pub fn wp_scene_example() -> Result<serde_json::Value, String> {
    let scene = renderer_scene::example()?;
    serde_json::to_value(scene).map_err(|e| e.to_string())
}

/// 解析并校验场景文件，返回规范化后的 JSON（前端拿去渲染）。
#[tauri::command]
pub fn wp_scene_load(path: String) -> Result<serde_json::Value, String> {
    let scene = renderer_scene::load_file(&path)?;
    serde_json::to_value(scene).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kind_from_source() {
        assert_eq!(WallpaperKind::detect(r"C:\a\b.mp4"), WallpaperKind::Video);
        assert_eq!(WallpaperKind::detect("/a/b.webm"), WallpaperKind::Video);
        assert_eq!(WallpaperKind::detect("/a/b.html"), WallpaperKind::Web);
        assert_eq!(
            WallpaperKind::detect("https://x.test/live"),
            WallpaperKind::Web
        );
        assert_eq!(WallpaperKind::detect("/a/b.scene"), WallpaperKind::Scene);
        assert_eq!(WallpaperKind::detect("/a/b.AVIF"), WallpaperKind::Image);
    }

    #[test]
    fn normalized_fixes_bad_values() {
        let c = WallpaperConfig {
            fps: 144,
            volume: 3.0,
            muted: true,
            source: "/x/y.png".into(),
            ..Default::default()
        }
        .normalized();
        assert_eq!(WallpaperConfig::default().fps, 30, "默认帧率是 30");
        assert_eq!(c.fps, 30, "非法帧率回落到默认 30（§6.5.2）");
        assert_eq!(c.volume, 0.0, "静音时音量归零");
        assert_eq!(c.kind, WallpaperKind::Image);
    }

    #[test]
    fn url_sources_pass_without_existing_file() {
        let c = WallpaperConfig {
            source: "https://example.test/a.html".into(),
            ..Default::default()
        }
        .normalized();
        assert!(c.source_ok());
        let missing = WallpaperConfig {
            source: "/definitely/not/here.png".into(),
            ..Default::default()
        }
        .normalized();
        assert!(!missing.source_ok());
        let empty = WallpaperConfig::default();
        assert!(!empty.source_ok());
    }

    #[test]
    fn persist_roundtrips_through_json() {
        let p = WallpaperPersist {
            slots: vec![EngineSlot {
                monitor: "DISPLAY1".into(),
                config: WallpaperConfig {
                    kind: WallpaperKind::Video,
                    source: r"C:\v\a.mp4".into(),
                    fill: FillMode::Contain,
                    fps: 30,
                    muted: false,
                    volume: 0.4,
                    looping: false,
                    web_input: true,
                },
            }],
            playlist: playlist::Playlist {
                entries: vec!["a.png".into(), "b.mp4".into()],
                order: playlist::Order::Shuffle,
                interval_sec: 600,
                enabled: true,
            },
        };
        let json = serde_json::to_string(&p).unwrap();
        let back: WallpaperPersist = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p, "配置写盘再读回必须完全一致");
    }

    #[test]
    fn patch_only_touches_given_field() {
        // 这里只校验 `ConfigPatch` → `WallpaperConfig` 的合并语义，
        // 不碰全局状态（避免测试间互相干扰）。
        let base = WallpaperConfig {
            source: "/x/y.png".into(),
            fps: 60,
            ..Default::default()
        }
        .normalized();
        let patched = ConfigPatch {
            fps: Some(30),
            ..Default::default()
        };
        let merged = patched.merged(base.clone()).normalized();
        assert_eq!(merged.fps, 30);
        assert_eq!(merged.source, base.source, "没提到的字段必须原样保留");
        assert_eq!(merged.fill, base.fill);
    }

    #[test]
    fn pause_combines_fullscreen_and_user() {
        use scheduler::{effective_fps, should_pause};
        assert!(!should_pause(false, false));
        assert!(should_pause(true, false));
        assert!(should_pause(false, true));
        assert_eq!(effective_fps(60, true, false), 0);
    }
}
