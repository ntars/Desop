//! 三种自启机制（T-M7-03）。
//!
//! | 方式 | 位置 | 优点 | 缺点 |
//! |---|---|---|---|
//! | 注册表 Run | `HKCU\...\CurrentVersion\Run` | 最简单、用户能在任务管理器里看到并关掉 | 登录后延迟启动，慢 |
//! | 任务计划 | `schtasks /SC ONLOGON` | 可提权、可延迟、可失败重试 | 用户不容易自己关 |
//! | 启动文件夹 | `%APPDATA%\...\Startup\Desop.lnk` | 用户完全可控（直接删图标） | 最慢，安全软件最常拦 |
//!
//! **互斥**：`apply()` 先清三种再装选中那种。用户切来切去不会留下两份同时在跑——
//! 这是 R-DES-22「卸载不留痕」的前置条件（三种都残留就不可能干净）。

use anyhow::Result;
use std::path::PathBuf;

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "Desop";
const TASK_NAME: &str = "Desop";
const LNK_NAME: &str = "Desop.lnk";

/// 启动参数：不弹任何窗口，安静地当桌面外壳。
pub const SILENT_ARG: &str = "--silent";

fn startup_dir() -> Result<PathBuf> {
    let appdata = std::env::var("APPDATA")
        .map_err(|_| anyhow::anyhow!("%APPDATA% 未设置，无法定位启动文件夹"))?;
    Ok(PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
        .join("Startup"))
}

fn lnk_path() -> Result<PathBuf> {
    Ok(startup_dir()?.join(LNK_NAME))
}

fn run_hidden(mut cmd: std::process::Command) -> Result<std::process::Output> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(cmd.output()?)
}

// ───────────────── 注册表 ─────────────────

pub fn registry_install(exe: &str) -> Result<()> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    super::shellmenu::set_string(
        HKEY_CURRENT_USER,
        RUN_KEY,
        RUN_VALUE,
        &format!("\"{exe}\" {SILENT_ARG}"),
    )
}

pub fn registry_remove() -> Result<()> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, KEY_SET_VALUE};
    super::shellmenu::delete_value(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE, KEY_SET_VALUE)
}

/// 读回 Run 项里登记的命令行（用于设置页显示「现在登记的是哪个 exe」）。
pub fn registry_query() -> Option<String> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    super::shellmenu::query_string(HKEY_CURRENT_USER, RUN_KEY, RUN_VALUE).ok()
}

// ───────────────── 任务计划 ─────────────────

pub fn task_install(exe: &str) -> Result<()> {
    let out = run_hidden({
        let mut c = std::process::Command::new("schtasks");
        c.args([
            "/Create",
            "/SC",
            "ONLOGON",
            "/TN",
            TASK_NAME,
            "/TR",
            &format!("\"{exe}\" {SILENT_ARG}"),
            "/RL",
            "LIMITED",
            "/F",
        ]);
        c
    })?;
    if !out.status.success() {
        anyhow::bail!(
            "schtasks /Create 失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

pub fn task_remove() -> Result<()> {
    let out = run_hidden({
        let mut c = std::process::Command::new("schtasks");
        c.args(["/Delete", "/TN", TASK_NAME, "/F"]);
        c
    })?;
    // 任务不存在时 schtasks 返回非 0，不是错误
    if !out.status.success() {
        tracing::debug!(
            "schtasks /Delete 未成功（多半本来就没有）：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

pub fn task_exists() -> bool {
    run_hidden({
        let mut c = std::process::Command::new("schtasks");
        c.args(["/Query", "/TN", TASK_NAME]);
        c
    })
    .map(|o| o.status.success())
    .unwrap_or(false)
}

// ───────────────── 启动文件夹 ─────────────────

/// 用 WScript.Shell 生成 .lnk。
///
/// 自己写 IShellLink COM 需要 6 个接口指针和一堆 `unsafe`，而这条路径的收益
/// （不依赖 PowerShell）在 Win11 上并不成立——PowerShell 是系统组件。
/// 全程 `-WindowStyle Hidden`，用户看不到一闪而过的黑框。
pub fn lnk_install(exe: &str) -> Result<()> {
    let lnk = lnk_path()?;
    if let Some(dir) = lnk.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let ps = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{lnk}');\
         $s.TargetPath='{exe}';\
         $s.Arguments='{SILENT_ARG}';\
         $s.WorkingDirectory='{wd}';\
         $s.IconLocation='{exe}';\
         $s.Save()",
        lnk = lnk.to_string_lossy().replace('\'', "''"),
        exe = exe.replace('\'', "''"),
        wd = PathBuf::from(exe)
            .parent()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default()
            .replace('\'', "''"),
    );
    let out = run_hidden({
        let mut c = std::process::Command::new("powershell");
        c.args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            &ps,
        ]);
        c
    })?;
    if !out.status.success() {
        anyhow::bail!(
            "创建启动快捷方式失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(())
}

pub fn lnk_remove() -> Result<()> {
    let p = lnk_path()?;
    match std::fs::remove_file(&p) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(anyhow::anyhow!("删除 {} 失败：{e}", p.display())),
    }
}

pub fn lnk_exists() -> bool {
    lnk_path().map(|p| p.exists()).unwrap_or(false)
}

// ───────────────── 门面 ─────────────────

/// 当前实际生效的自启项（可能多项，说明历史上没清干净）。
pub fn state() -> Vec<String> {
    let mut out = Vec::new();
    if registry_query().is_some() {
        out.push("registry".to_string());
    }
    if task_exists() {
        out.push("task".to_string());
    }
    if lnk_exists() {
        out.push("folder".to_string());
    }
    out
}

/// 先全清再装。`mode = "off"` 就只清。
pub fn apply(mode: &str, exe: &str) -> Result<Vec<String>> {
    // 顺序无关，但全清是互斥的前提
    registry_remove()?;
    task_remove()?;
    lnk_remove()?;
    match mode {
        "registry" => registry_install(exe)?,
        "task" => task_install(exe)?,
        "folder" => lnk_install(exe)?,
        "off" => {}
        other => anyhow::bail!("不认识的自启方式：{other}"),
    }
    Ok(state())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_arg_is_a_long_flag() {
        // 解析器认 `--` 开头的长参数；改名会让 cli 静默忽略
        assert!(SILENT_ARG.starts_with("--"));
    }

    #[test]
    fn startup_dir_ends_with_startup() {
        std::env::set_var("APPDATA", r"C:\Users\x\AppData\Roaming");
        let p = startup_dir().unwrap();
        assert!(p.to_string_lossy().ends_with(r"Programs\Startup"));
        assert!(lnk_path().unwrap().to_string_lossy().ends_with("Desop.lnk"));
    }
}
