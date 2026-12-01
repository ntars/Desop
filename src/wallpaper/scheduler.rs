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
}
