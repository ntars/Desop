//! 守护逻辑。正式形态是独立 exe `desop-watchdog.exe`（M7 打包）。
//!
//! watchdog 拉起 desop.exe，每 2s 检查存活，挂了则拉起；连续 3 次失败弹窗告知。

/// 检查间隔。
pub const CHECK_INTERVAL_SECS: u64 = 2;
/// 连续拉起次数上限。
pub const MAX_RESTARTS: u32 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogDecision {
    Keep,
    Restart,
    GiveUp,
}

/// 纯逻辑：根据连续失败次数决定下一步。
pub fn decide(consecutive_failures: u32) -> WatchdogDecision {
    if consecutive_failures == 0 {
        WatchdogDecision::Keep
    } else if consecutive_failures >= MAX_RESTARTS {
        WatchdogDecision::GiveUp
    } else {
        WatchdogDecision::Restart
    }
}

#[cfg(test)]
mod decision_tests {
    use super::*;

    #[test]
    fn restart_then_give_up() {
        assert_eq!(decide(0), WatchdogDecision::Keep);
        assert_eq!(decide(1), WatchdogDecision::Restart);
        assert_eq!(decide(2), WatchdogDecision::Restart);
        assert_eq!(decide(3), WatchdogDecision::GiveUp);
    }
}

// ───────────── 运行期辅助（T-M7-04） ─────────────

/// 检查间隔。手册要求「强杀 3 秒内拉起」：1s 检测 + 至多 2s 等待 = 最坏 3s。
pub const LIVE_CHECK_SECS: u64 = 1;
/// 连续拉起失败上限。手册要「强杀 5 次 5 次都恢复」，上限留到 8 次，
/// 超过才算「这程序根本起不来」，避免无限重启把机器拖死。
pub const MAX_SPAWN_FAILURES: u32 = 8;
/// 检测到进程消失后等多久再拉起（给系统回收句柄的时间）。
pub const RESPAWN_DELAY_SECS: u64 = 2;

/// 主程序正常退出时留下的「再见标记」。watchdog 看到标记就不再拉起——
/// 否则用户从托盘点「退出」会被立刻拉回来，变成卸载不掉的东西。
pub fn bye_path(pid: u32) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("desop-{pid}.bye"))
}

/// watchdog 自己的单实例锁。
pub fn lock_path() -> std::path::PathBuf {
    std::env::temp_dir().join("desop-watchdog.lock")
}

/// 进程是否还活着（实现放在 `platform`，Win32 调用只允许出现在那里）。
pub fn pid_alive(pid: u32) -> bool {
    crate::platform::pid_alive(pid)
}

/// 互斥体缺失的容忍次数（§6.10）。主进程有启动期：pid 已经能查到，
/// 但 `Global\DesopMainRunning` 还没建出来。这段时间不能算死。
pub const MAIN_MUTEX_GRACE_TICKS: u32 = 3;

/// 主进程是否存活。
///
/// `missing` = 「pid 活着但互斥体不存在」已经连续出现的次数。
/// - pid 不在了 → 死；
/// - pid 在、互斥体在 → 活；
/// - pid 在、互斥体不在 → 容忍 [`MAIN_MUTEX_GRACE_TICKS`] 次（启动期），之后判死。
///
/// 为什么不用「pid 活着就算活」：pid 会被复用，主进程崩溃后可能立刻被别的
/// 进程占掉，那样守护永远不拉起（见 `platform/win32/mutex.rs` 的注释）。
pub fn main_alive(pid: u32, missing: u32) -> bool {
    if !pid_alive(pid) {
        return false;
    }
    #[cfg(windows)]
    {
        if crate::platform::main_mutex_exists() {
            return true;
        }
        missing < MAIN_MUTEX_GRACE_TICKS
    }
    #[cfg(not(windows))]
    {
        let _ = missing;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_cover_the_acceptance_criteria() {
        // 手册：强杀 5 次都要恢复；上限必须大于 5
        const { assert!(MAX_SPAWN_FAILURES > 5) };
        // 手册：3 秒内拉起
        const { assert!(LIVE_CHECK_SECS + RESPAWN_DELAY_SECS <= 3) };
    }

    #[test]
    fn bye_path_is_pid_specific() {
        assert_ne!(bye_path(1), bye_path(2));
        assert!(bye_path(42).to_string_lossy().contains("42"));
    }

    #[test]
    fn pid_zero_is_never_alive() {
        assert!(!pid_alive(0));
    }

    #[test]
    fn dead_pid_is_dead_regardless_of_grace() {
        assert!(!main_alive(0, 0));
        assert!(!main_alive(0, 99), "pid 没了就不该再看互斥体容忍度");
    }

    #[test]
    fn grace_constant_is_short_enough_for_the_3s_criterion() {
        // 手册「强杀 3 秒内拉起」：容忍窗口不能把判定拖长
        const { assert!(MAIN_MUTEX_GRACE_TICKS as u64 * LIVE_CHECK_SECS <= 3) };
    }
}
