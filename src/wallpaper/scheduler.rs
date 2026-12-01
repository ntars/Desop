//! 帧率控制与全屏暂停调度（R-DES-12 / R-DES-13）。

/// 允许的帧率档位。
pub const FPS_CHOICES: [u32; 3] = [15, 30, 60];

/// 帧间隔（毫秒）；非法值按 60fps 处理。
pub fn frame_interval_ms(fps: u32) -> u64 {
    match fps {
        0 => 1000 / 60,
        f => 1000 / f as u64,
    }
}

/// 单帧预算：R-DES-07 要求 ≤ 16ms。
pub const FRAME_BUDGET_MS: f32 = 16.0;

pub fn over_budget(frame_ms: f32) -> bool {
    frame_ms > FRAME_BUDGET_MS
}

/// R-DES-12：帧率随场景降级。全屏时返回 0（= 停止出帧，不只是降帧）。
pub fn effective_fps(configured: u32, fullscreen: bool, user_paused: bool) -> u32 {
    if fullscreen || user_paused {
        0
    } else {
        configured
    }
}

/// 全屏→暂停、退出全屏→恢复；用户手动暂停优先（不会被全屏恢复覆盖）。
pub fn should_pause(fullscreen: bool, user_paused: bool) -> bool {
    fullscreen || user_paused
}

// ───────────── 功耗策略（§6.5.3） ─────────────

/// 电池低于这个百分比就停播动态壁纸。
pub const LOW_BATTERY_PERCENT: i32 = 20;
/// 电池供电时的动态帧率上限。
pub const BATTERY_FPS_CAP: u32 = 15;
/// 超过这个像素数（4K）且 60fps 时强制降到 30。
pub const FOUR_K_FPS_CAP: u32 = 30;

/// 电源状态快照。台式机 `battery_percent = None` 且 `on_battery = false`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PowerState {
    pub on_battery: bool,
    pub battery_percent: Option<i32>,
}

impl PowerState {
    /// 交流电（或台式机）→ 不做任何限制。
    pub fn is_ac(&self) -> bool {
        !self.on_battery
    }

    /// 电池耗尽保护：在电池上且电量低于阈值。
    pub fn is_low_battery(&self) -> bool {
        match (self.on_battery, self.battery_percent) {
            (true, Some(p)) => p < LOW_BATTERY_PERCENT,
            _ => false,
        }
    }
}

/// 动态壁纸是否必须停（返回 `Some(原因)`）。`None` = 可以播。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseReason {
    Fullscreen,
    UserPaused,
    LowBattery,
    /// 游戏模式（§6.9）：全屏游戏里不抢 GPU
    GameMode,
}

impl PauseReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fullscreen => "fullscreen",
            Self::UserPaused => "user",
            Self::LowBattery => "battery",
            Self::GameMode => "game",
        }
    }
}

/// 综合判断停播原因。优先级：用户手动 > 游戏模式 > 全屏 > 低电量
/// （用户点了暂停就显示「已暂停」，不要改成「全屏中」）。
pub fn pause_reason(
    fullscreen: bool,
    user_paused: bool,
    power: &PowerState,
) -> Option<PauseReason> {
    pause_reason_with_game(fullscreen, user_paused, power, false)
}

/// 带游戏模式的完整版本（§6.9）。
pub fn pause_reason_with_game(
    fullscreen: bool,
    user_paused: bool,
    power: &PowerState,
    game_mode: bool,
) -> Option<PauseReason> {
    if user_paused {
        return Some(PauseReason::UserPaused);
    }
    if game_mode {
        return Some(PauseReason::GameMode);
    }
    if fullscreen {
        return Some(PauseReason::Fullscreen);
    }
    if power.is_low_battery() {
        return Some(PauseReason::LowBattery);
    }
    None
}

/// 实际出帧率。0 = 不出帧。
pub fn effective_fps_power(
    configured: u32,
    fullscreen: bool,
    user_paused: bool,
    power: &PowerState,
) -> u32 {
    if pause_reason(fullscreen, user_paused, power).is_some() {
        return 0;
    }
    if power.on_battery {
        return configured.min(BATTERY_FPS_CAP);
    }
    configured
}

/// 4K 及以上 + 60fps → 降到 30。返回 `(帧率, 是否降过)`。
///
/// 手册要求「强制降 30 并提示」，所以第二个返回值用来决定要不要弹提示。
pub fn cap_for_resolution(fps: u32, width: u32, height: u32) -> (u32, bool) {
    let is_4k = width >= 3840 || height >= 2160;
    if is_4k && fps > FOUR_K_FPS_CAP {
        (FOUR_K_FPS_CAP, true)
    } else {
        (fps, false)
    }
}

/// 多屏策略：只有主屏播动态，副屏显示静态首帧（§6.5.3）。
///
/// 返回该屏是否应该播放动画。
pub fn should_animate_on(monitor: &str, primary: &str, pause: Option<PauseReason>) -> bool {
    if pause.is_some() {
        return false;
    }
    monitor.is_empty() || primary.is_empty() || monitor == primary
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_interval_matches_fps() {
        assert_eq!(frame_interval_ms(60), 16);
        assert_eq!(frame_interval_ms(30), 33);
        assert_eq!(frame_interval_ms(15), 66);
        assert_eq!(frame_interval_ms(0), 16);
    }

    #[test]
    fn budget_detection() {
        assert!(!over_budget(15.9));
        assert!(over_budget(16.1));
    }

    #[test]
    fn fullscreen_zeroes_fps() {
        assert_eq!(effective_fps(60, true, false), 0);
        assert_eq!(effective_fps(60, false, true), 0);
        assert_eq!(effective_fps(30, false, false), 30);
    }

    #[test]
    fn pause_follows_either_signal() {
        assert!(should_pause(true, false));
        assert!(should_pause(false, true));
        assert!(!should_pause(false, false));
    }

    fn ac() -> PowerState {
        PowerState::default()
    }

    fn battery(pct: i32) -> PowerState {
        PowerState {
            on_battery: true,
            battery_percent: Some(pct),
        }
    }

    #[test]
    fn ac_never_throttles() {
        assert_eq!(effective_fps_power(60, false, false, &ac()), 60);
        assert_eq!(effective_fps_power(15, false, false, &ac()), 15);
        assert!(pause_reason(false, false, &ac()).is_none());
    }

    #[test]
    fn on_battery_caps_to_15fps() {
        assert_eq!(effective_fps_power(60, false, false, &battery(80)), 15);
        assert_eq!(effective_fps_power(30, false, false, &battery(80)), 15);
        // 本来就低于上限的档位不被抬高
        assert_eq!(effective_fps_power(15, false, false, &battery(80)), 15);
    }

    #[test]
    fn low_battery_stops_animation() {
        assert_eq!(
            pause_reason(false, false, &battery(19)),
            Some(PauseReason::LowBattery)
        );
        assert_eq!(effective_fps_power(60, false, false, &battery(19)), 0);
        // 20% 是「不小于」的边界：19 停，20 不停
        assert!(pause_reason(false, false, &battery(20)).is_none());
        assert_eq!(effective_fps_power(60, false, false, &battery(20)), 15);
    }

    #[test]
    fn game_mode_pauses_but_user_pause_still_wins() {
        assert_eq!(
            pause_reason_with_game(false, false, &ac(), true),
            Some(PauseReason::GameMode)
        );
        assert_eq!(
            pause_reason_with_game(true, false, &ac(), true),
            Some(PauseReason::GameMode),
            "游戏模式优先于普通全屏（原因要更具体）"
        );
        assert_eq!(
            pause_reason_with_game(true, true, &ac(), true),
            Some(PauseReason::UserPaused)
        );
        assert_eq!(effective_fps_power(60, false, false, &ac()), 60);
    }

    #[test]
    fn game_mode_reason_string_is_stable() {
        assert_eq!(PauseReason::GameMode.as_str(), "game");
    }

    #[test]
    fn user_pause_wins_over_fullscreen_and_battery() {
        assert_eq!(
            pause_reason(true, true, &battery(5)),
            Some(PauseReason::UserPaused)
        );
        assert_eq!(
            pause_reason(true, false, &battery(5)),
            Some(PauseReason::Fullscreen)
        );
    }

    #[test]
    fn desktop_without_battery_is_treated_as_ac() {
        let p = PowerState {
            on_battery: false,
            battery_percent: None,
        };
        assert!(!p.is_low_battery());
        assert_eq!(effective_fps_power(60, false, false, &p), 60);
    }

    #[test]
    fn four_k_at_60_is_capped_to_30() {
        assert_eq!(cap_for_resolution(60, 3840, 2160), (30, true));
        assert_eq!(cap_for_resolution(60, 5120, 1440), (30, true), "超宽也算");
        assert_eq!(cap_for_resolution(60, 2560, 1440), (60, false));
        assert_eq!(cap_for_resolution(30, 3840, 2160), (30, false));
        assert_eq!(cap_for_resolution(15, 3840, 2160), (15, false));
    }

    #[test]
    fn only_primary_monitor_animates() {
        assert!(should_animate_on("A", "A", None));
        assert!(!should_animate_on("B", "A", None));
        // 暂停时谁都不动
        assert!(!should_animate_on("A", "A", Some(PauseReason::LowBattery)));
        // 名称缺失的极端情况按「播」处理，宁可多播也不白屏
        assert!(should_animate_on("", "A", None));
    }
}
