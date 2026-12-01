//! 游戏模式（§6.9）：全屏游戏时把「好看但不必要」的活儿全停掉。
//!
//! 判据用 Windows 自己的 `SHQueryUserNotificationState`，不猜进程名：
//! 系统已经知道「现在有个 D3D 全屏应用独占屏幕」「正在放演示」，这两个
//! 状态就是游戏/演示模式的权威信号，比自己维护游戏名单可靠得多。
//!
//! 生效后做四件事（都是「省电 + 别抢 GPU」）：
//! 1. 壁纸停止出帧（`wallpaper::scheduler::PauseReason::GameMode`）；
//! 2. 小组件与菜单栏轮询降到 5s；
//! 3. 毛玻璃/阴影关掉（`ui` 侧读 `gameMode` 后切到扁平令牌）；
//! 4. Dock 保持自动隐藏。
//!
//! 手动开关优先级最高：用户在打游戏时也可能想手动关掉，反之亦然。

use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// 游戏模式下各项轮询的间隔（毫秒）。
pub const GAME_POLL_INTERVAL_MS: u64 = 5000;
/// 正常间隔（毫秒），给前端做对比用。
pub const NORMAL_POLL_INTERVAL_MS: u64 = 1000;

/// 配置（落在 `AppConfig.game`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct GameModeConfig {
    /// 自动识别全屏游戏
    pub auto: bool,
    /// 手动强制开启（优先于 auto）
    pub manual: bool,
    /// 手动强制关闭（优先于 auto，用于「我知道我在全屏但这不要紧」）
    pub force_off: bool,
}

impl Default for GameModeConfig {
    fn default() -> Self {
        Self {
            auto: true,
            manual: false,
            force_off: false,
        }
    }
}

/// 运行时状态（不落盘）。
#[derive(Debug, Clone, Default)]
struct Runtime {
    /// 上一次算出的 effective，用于只在变化时广播
    last: bool,
    /// 最近一次系统信号（诊断用）
    system_fullscreen: bool,
}

static RT: Mutex<Option<Runtime>> = Mutex::new(None);

fn with_rt<R>(f: impl FnOnce(&mut Runtime) -> R) -> R {
    let mut g = RT.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Runtime::default))
}

/// 纯逻辑：三票决定生效与否。
///
/// 优先级：`manual` > `force_off` > `auto && system_fullscreen`。
/// 两个手动开关同时为真时按「开」处理——用户点了「现在进入游戏模式」，
/// 说明他此刻就想要安静，另一个勾是上次留下的。
pub fn effective(cfg: &GameModeConfig, system_fullscreen: bool) -> bool {
    if cfg.manual {
        return true;
    }
    if cfg.force_off {
        return false;
    }
    cfg.auto && system_fullscreen
}

/// 当前是否处于游戏模式（读缓存，不每次问系统）。
pub fn is_on() -> bool {
    with_rt(|r| r.last)
}

/// 当前该用的轮询间隔。
pub fn poll_interval_ms() -> u64 {
    if is_on() {
        GAME_POLL_INTERVAL_MS
    } else {
        NORMAL_POLL_INTERVAL_MS
    }
}

fn config(app: &AppHandle) -> GameModeConfig {
    let _ = app;
    crate::app::config::load_global().game
}

fn save_config(app: &AppHandle, game: GameModeConfig) -> Result<(), String> {
    let _ = app;
    let mut all = crate::app::config::load_global();
    all.game = game;
    crate::app::config::save_global(&all)
}

/// 重新评估一次；状态变化时广播 `game:mode`。
///
/// 由 5s 轮询线程调用（见 `app::lifecycle`），也可在设置页改动后手动调用。
pub fn refresh(app: &AppHandle) -> bool {
    let cfg = config(app);
    let system_fullscreen = crate::platform::game_fullscreen();
    let now = effective(&cfg, system_fullscreen);
    let changed = with_rt(|r| {
        r.system_fullscreen = system_fullscreen;
        let changed = r.last != now;
        r.last = now;
        changed
    });
    if changed {
        tracing::info!(on = now, "游戏模式切换");
        let _ = app.emit(
            "game:mode",
            serde_json::json!({ "on": now, "pollMs": poll_interval_ms() }),
        );
    }
    now
}

/// 前端视图。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameModeView {
    pub on: bool,
    pub config: GameModeConfig,
    /// 系统是否报告全屏独占（用于在设置页解释「为什么自动打开了」）
    pub system_fullscreen: bool,
    pub poll_ms: u64,
}

pub fn view(app: &AppHandle) -> GameModeView {
    let cfg = config(app);
    let (on, system_fullscreen) = with_rt(|r| (r.last, r.system_fullscreen));
    GameModeView {
        on,
        config: cfg,
        system_fullscreen,
        poll_ms: if on {
            GAME_POLL_INTERVAL_MS
        } else {
            NORMAL_POLL_INTERVAL_MS
        },
    }
}

#[tauri::command]
pub fn part_game_mode_state(app: AppHandle) -> Result<String, String> {
    serde_json::to_string(&view(&app)).map_err(|e| e.to_string())
}

/// 改配置并立刻重算。
#[tauri::command]
pub fn part_game_mode_set(
    app: AppHandle,
    auto: Option<bool>,
    manual: Option<bool>,
    force_off: Option<bool>,
) -> Result<String, String> {
    let mut cfg = config(&app);
    if let Some(v) = auto {
        cfg.auto = v;
    }
    if let Some(v) = manual {
        cfg.manual = v;
        // 手动开就顺手清掉「强制关」，否则用户会看到开了却还是关着
        if v {
            cfg.force_off = false;
        }
    }
    if let Some(v) = force_off {
        cfg.force_off = v;
        if v {
            cfg.manual = false;
        }
    }
    save_config(&app, cfg)?;
    refresh(&app);
    part_game_mode_state(app)
}

/// 5s 轮询线程：只看一个系统状态，比事件钩子简单且不会漏。
pub fn spawn_watch(app: AppHandle) {
    // 先算一次，避免启动后 5s 内壁纸在游戏里还播着
    refresh(&app);
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        refresh(&app);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(auto: bool, manual: bool, force_off: bool) -> GameModeConfig {
        GameModeConfig {
            auto,
            manual,
            force_off,
        }
    }

    #[test]
    fn default_is_auto_on() {
        let d = GameModeConfig::default();
        assert!(d.auto);
        assert!(!d.manual && !d.force_off);
    }

    #[test]
    fn auto_follows_system_fullscreen() {
        let c = cfg(true, false, false);
        assert!(effective(&c, true));
        assert!(!effective(&c, false));
    }

    #[test]
    fn manual_wins_over_everything() {
        assert!(effective(&cfg(true, true, false), false));
        assert!(
            effective(&cfg(false, true, true), false),
            "手动开优先于强制关"
        );
    }

    #[test]
    fn force_off_blocks_auto() {
        assert!(!effective(&cfg(true, false, true), true));
        assert!(!effective(&cfg(false, false, true), true));
    }

    #[test]
    fn auto_off_never_triggers() {
        assert!(!effective(&cfg(false, false, false), true));
    }

    #[test]
    fn intervals_differ_by_five_times() {
        assert_eq!(NORMAL_POLL_INTERVAL_MS, 1000);
        assert_eq!(GAME_POLL_INTERVAL_MS, 5000);
        assert_eq!(GAME_POLL_INTERVAL_MS / NORMAL_POLL_INTERVAL_MS, 5);
    }
}
