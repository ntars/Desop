//! 守护进程（T-M7-04 / D-24）——独立 exe，只做「看主进程是否还活着，挂了就拉起来」。
//!
//! 用法（由主程序自动启动，用户不需要手动跑）：
//! ```text
//! desop-watchdog.exe --watch <pid> --exe <desop.exe 的完整路径>
//! ```
//!
//! 设计约束：
//! - **正常退出不拉起**。主程序退出前写 `%TEMP%\desop-<pid>.bye`，本进程看到就退出。
//!   否则托盘「退出」会被立刻拉回来，成了用户关不掉的东西。
//! - **拉起失败有上限**（8 次），避免主程序本身坏了导致无限重启。
//! - **单实例**，靠 `%TEMP%\desop-watchdog.lock` 里记的 pid 判断，防止多开互相打架。

use std::time::Duration;

use desop::daemon::watchdog::{
    bye_path, decide, lock_path, main_alive, pid_alive, WatchdogDecision, LIVE_CHECK_SECS,
    MAX_SPAWN_FAILURES, RESPAWN_DELAY_SECS,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut watch: u32 = 0;
    let mut exe = String::new();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--watch" => {
                watch = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
                i += 2;
            }
            "--exe" => {
                exe = args.get(i + 1).cloned().unwrap_or_default();
                i += 2;
            }
            _ => i += 1,
        }
    }
    if watch == 0 || exe.is_empty() {
        eprintln!("usage: desop-watchdog --watch <pid> --exe <path>");
        std::process::exit(2);
    }

    // 单实例：锁文件里那个 watchdog 还活着就退出
    let lock = lock_path();
    if let Ok(prev) = std::fs::read_to_string(&lock) {
        if let Ok(p) = prev.trim().parse::<u32>() {
            if p != std::process::id() && pid_alive(p) {
                eprintln!("已有 watchdog 在跑（pid {p}），本实例退出");
                return;
            }
        }
    }
    let _ = std::fs::write(&lock, std::process::id().to_string());

    let mut failures: u32 = 0;
    // 「pid 活着但互斥体不在」的连续次数，用于容忍主进程启动期（§6.10）
    let mut missing: u32 = 0;
    loop {
        std::thread::sleep(Duration::from_secs(LIVE_CHECK_SECS));
        let alive = main_alive(watch, missing);
        if !alive && pid_alive(watch) {
            missing = missing.saturating_add(1);
        } else {
            missing = 0;
        }
        if alive {
            failures = 0;
            continue;
        }

        // 主程序是「自己退出的」还是「被杀掉的」——只差一个标记文件
        let bye = bye_path(watch);
        if bye.exists() {
            let _ = std::fs::remove_file(&bye);
            eprintln!("主进程正常退出（pid {watch}），watchdog 退出");
            return;
        }

        match decide(failures) {
            WatchdogDecision::Keep => continue,
            WatchdogDecision::GiveUp => {
                eprintln!("连续 {failures} 次拉起失败，放弃。请手动检查 {exe}");
                let _ = std::fs::remove_file(&lock);
                std::process::exit(1);
            }
            WatchdogDecision::Restart => {
                std::thread::sleep(Duration::from_secs(RESPAWN_DELAY_SECS));
                if pid_alive(watch) {
                    // 等待期间被别的机制拉起来了
                    failures = 0;
                    continue;
                }
                let mut cmd = std::process::Command::new(&exe);
                cmd.arg("--silent");
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                match cmd.spawn() {
                    Ok(child) => {
                        eprintln!("已拉起主进程，新 pid {}", child.id());
                        watch = child.id();
                        failures = 0;
                    }
                    Err(e) => {
                        failures += 1;
                        eprintln!("拉起失败（第 {failures}/{MAX_SPAWN_FAILURES} 次）：{e}");
                    }
                }
            }
        }
    }
}
