//! 播放列表与定时切换（T-M5-12）。
//!
//! 定时器放在后端而不是前端：壁纸窗口可能被销毁重建（切主题、多屏变化），
//! 前端 `setTimeout` 会跟着丢；后端线程只依赖 AppHandle。

use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Order {
    #[default]
    Sequential,
    Shuffle,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub entries: Vec<String>,
    pub order: Order,
    /// 切换间隔（秒），10–86400
    pub interval_sec: u32,
    pub enabled: bool,
}

impl Default for Playlist {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            order: Order::Sequential,
            interval_sec: 600,
            enabled: false,
        }
    }
}

impl Playlist {
    pub fn normalized(mut self) -> Self {
        self.interval_sec = self.interval_sec.clamp(10, 86_400);
        self.entries.retain(|e| !e.trim().is_empty());
        if self.entries.is_empty() {
            self.enabled = false;
        }
        self
    }
}

struct Running {
    list: Playlist,
    index: usize,
    started: Instant,
    /// 随机序的游标（简单 LCG，不引 rand 依赖）
    seed: u64,
}

static CURRENT: Mutex<Option<Playlist>> = Mutex::new(None);
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);
/// 定时线程只允许起一次
static TIMER: Mutex<bool> = Mutex::new(false);

pub fn get() -> Playlist {
    CURRENT
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

/// 恢复时用：只记配置不启动、不广播。
pub fn set_quiet(list: Playlist) {
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(list.normalized());
}

pub fn is_running() -> bool {
    RUNNING.lock().unwrap_or_else(|e| e.into_inner()).is_some()
}

pub fn set(app: &AppHandle, list: Playlist) -> Playlist {
    let list = list.normalized();
    *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(list.clone());
    if !list.enabled {
        stop();
    } else {
        start(app);
    }
    let _ = app.emit("wp:playlist", list.clone());
    list
}

pub fn start(app: &AppHandle) {
    let list = get();
    if list.entries.is_empty() {
        tracing::warn!("播放列表为空，忽略启动");
        return;
    }
    {
        let mut run = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        *run = Some(Running {
            list: list.clone(),
            index: 0,
            started: Instant::now(),
            seed: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E37_79B9),
        });
    }
    spawn_timer(app.clone());
    apply_current(app, &list.entries[0]);
}

pub fn stop() {
    *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// 手动/定时切到下一张。
pub fn advance(app: &AppHandle) -> Option<String> {
    let next = {
        let mut run = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
        let r = run.as_mut()?;
        let len = r.list.entries.len();
        if len == 0 {
            return None;
        }
        let idx = match r.list.order {
            Order::Sequential => (r.index + 1) % len,
            Order::Shuffle => {
                // 单步 LCG（Numerical Recipes 常数），再取模；长度 1 时原地
                r.seed = r.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                if len <= 1 {
                    r.index
                } else {
                    let mut n = (r.seed >> 33) as usize % len;
                    if n == r.index {
                        n = (n + 1) % len;
                    }
                    n
                }
            }
        };
        r.index = idx;
        r.started = Instant::now();
        Some(r.list.entries[idx].clone())
    };
    if let Some(path) = &next {
        apply_current(app, path);
        let _ = app.emit("wp:playlist-next", path.clone());
    }
    next
}

/// 把播放列表的一项变成壁纸配置（沿用当前 fill/fps 等设置）。
fn apply_current(app: &AppHandle, source: &str) {
    let state = crate::wallpaper::build_state(app);
    let current = state
        .slots
        .iter()
        .find(|s| s.monitor.is_empty())
        .or_else(|| state.slots.first())
        .map(|s| s.config.clone())
        .unwrap_or_default();
    let cfg = crate::wallpaper::WallpaperConfig {
        source: source.to_string(),
        ..current
    };
    if let Err(e) = crate::wallpaper::set_config(app, "", cfg) {
        tracing::warn!(error = %e, source, "播放列表切换失败");
    }
}

fn spawn_timer(app: AppHandle) {
    {
        let mut started = TIMER.lock().unwrap_or_else(|e| e.into_inner());
        if *started {
            return;
        }
        *started = true;
    }
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let due = {
                let run = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
                match run.as_ref() {
                    // 停止后线程退出；下次 start 会重新起一条
                    None => break,
                    Some(r) => {
                        r.started.elapsed() >= Duration::from_secs(r.list.interval_sec as u64)
                    }
                }
            };
            if due {
                advance(&app);
            }
        }
        let mut started = TIMER.lock().unwrap_or_else(|e| e.into_inner());
        *started = false;
    });
}

#[tauri::command]
pub fn wp_playlist_get() -> Playlist {
    get()
}

#[tauri::command]
pub fn wp_playlist_set(app: AppHandle, list: Playlist) -> Playlist {
    set(&app, list)
}

#[tauri::command]
pub fn wp_playlist_start(app: AppHandle) -> bool {
    start(&app);
    is_running()
}

#[tauri::command]
pub fn wp_playlist_stop() -> bool {
    stop();
    false
}

#[tauri::command]
pub fn wp_playlist_next(app: AppHandle) -> Option<String> {
    advance(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_is_clamped() {
        let p = Playlist {
            interval_sec: 1,
            ..Default::default()
        }
        .normalized();
        assert_eq!(p.interval_sec, 10);
        let p = Playlist {
            interval_sec: 999_999,
            ..Default::default()
        }
        .normalized();
        assert_eq!(p.interval_sec, 86_400);
    }

    #[test]
    fn empty_entries_disable_playlist() {
        let p = Playlist {
            entries: vec!["  ".into()],
            enabled: true,
            ..Default::default()
        }
        .normalized();
        assert!(p.entries.is_empty());
        assert!(!p.enabled, "没有条目就不该处于启用态");
    }

    #[test]
    fn sequential_wraps_around() {
        let entries: Vec<String> = vec!["a".into(), "b".into(), "c".into()];
        let mut idx = 2;
        idx = (idx + 1) % entries.len();
        assert_eq!(idx, 0);
    }

    #[test]
    fn shuffle_never_repeats_current() {
        // 与 advance 内同一算法，验证「长度 > 1 时一定换一张」
        let len = 5;
        let mut seed = 42u64;
        let mut cur = 0usize;
        for _ in 0..50 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let mut n = (seed >> 33) as usize % len;
            if n == cur {
                n = (n + 1) % len;
            }
            assert_ne!(n, cur);
            cur = n;
        }
    }
}
