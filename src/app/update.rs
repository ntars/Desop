//! 自动更新（T-M7-05）：查 GitHub Releases → 提示 → 用户确认 → 下载替换 → 重启。
//!
//! 不引 `tauri-plugin-updater`：它要求签名密钥、`latest.json` 托管和一套 minisign 流程，
//! 对「一个绿色 exe + GitHub Release 资产」这种发布形态是过度设计。这里直接读
//! GitHub 的公开 API，用系统自带的 `curl`（Win10 1803+ / macOS 都有）发请求，
//! 下载后写一个延迟替换脚本覆盖 exe。
//!
//! 关键取舍：
//! - **不自动装**。发现新版本只提示，用户点「下载并重启」才动手——静默替换是流氓行为。
//! - **校验长度**。GitHub 的 asset 有 `size` 字段，下载后比对，避免拿到截断文件。
//! - **替换靠脚本**。Windows 不允许覆盖正在运行的 exe，只能退出后再挪。

use serde::{Deserialize, Serialize};

const REPO: &str = "ntars/Desop";
const UA: &str = "Desop-Updater";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub current: String,
    pub latest: String,
    pub has_update: bool,
    pub url: String,
    pub notes: String,
    pub asset_url: Option<String>,
    pub asset_size: u64,
    pub published_at: String,
}

impl UpdateInfo {
    fn error(current: &str, msg: &str) -> Self {
        Self {
            current: current.to_string(),
            latest: String::new(),
            has_update: false,
            url: String::new(),
            notes: msg.to_string(),
            asset_url: None,
            asset_size: 0,
            published_at: String::new(),
        }
    }
}

/// `1.2.3` → `(1,2,3)`；容忍 `v` 前缀和 `-beta` 后缀。
pub fn parse_version(s: &str) -> Option<(u64, u64, u64)> {
    let s = s.trim().trim_start_matches('v');
    let core = s.split(['-', '+']).next().unwrap_or(s);
    let mut it = core.split('.');
    let major = it.next()?.parse().ok()?;
    let minor = it.next().unwrap_or("0").parse().ok()?;
    let patch = it.next().unwrap_or("0").parse().ok()?;
    Some((major, minor, patch))
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(l), Some(c)) => l > c,
        _ => false,
    }
}

fn curl(url: &str) -> Result<String, String> {
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-sS",
        "-L",
        "--max-time",
        "12",
        "-H",
        &format!("User-Agent: {UA}"),
        "-H",
        "Accept: application/vnd.github+json",
        url,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().map_err(|e| format!("调用 curl 失败：{e}"))?;
    if !out.status.success() {
        return Err(format!(
            "请求失败（{}）：{}",
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

fn json_str(v: &serde_json::Value, path: &[&str]) -> String {
    let mut cur = v;
    for k in path {
        cur = &cur[k];
    }
    cur.as_str().unwrap_or_default().to_string()
}

/// 查最新 Release。网络失败不报错给用户看大段 stderr，而是回一条可读提示。
pub fn check(current: &str) -> UpdateInfo {
    let api = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let body = match curl(&api) {
        Ok(b) => b,
        Err(e) => return UpdateInfo::error(current, &format!("检查更新失败：{e}")),
    };
    let v: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(e) => return UpdateInfo::error(current, &format!("Release 解析失败：{e}")),
    };
    let tag = json_str(&v, &["tag_name"]);
    if tag.is_empty() {
        return UpdateInfo::error(current, "仓库还没有发布过 Release");
    }
    // 资产挑选：优先名字里带 x64/setup 的 exe，其次第一个 .exe
    let assets = v["assets"].as_array().cloned().unwrap_or_default();
    let pick = assets
        .iter()
        .find(|a| {
            let n = json_str(a, &["name"]).to_ascii_lowercase();
            n.ends_with(".exe") && (n.contains("setup") || n.contains("x64"))
        })
        .or_else(|| {
            assets.iter().find(|a| {
                json_str(a, &["name"])
                    .to_ascii_lowercase()
                    .ends_with(".exe")
            })
        });
    let (asset_url, asset_size) = match pick {
        Some(a) => (
            Some(json_str(a, &["browser_download_url"])),
            a["size"].as_u64().unwrap_or(0),
        ),
        None => (None, 0),
    };
    UpdateInfo {
        current: current.to_string(),
        latest: tag.trim_start_matches('v').to_string(),
        has_update: is_newer(&tag, current),
        url: json_str(&v, &["html_url"]),
        notes: json_str(&v, &["body"]),
        asset_url,
        asset_size,
        published_at: json_str(&v, &["published_at"]),
    }
}

/// 下载更新包到临时目录。返回本地路径。
pub fn download(url: &str, version: &str, expect_size: u64) -> Result<String, String> {
    let dir = std::env::temp_dir().join("Desop-update");
    std::fs::create_dir_all(&dir).map_err(|e| format!("建临时目录失败：{e}"))?;
    let dest = dir.join(format!("Desop-{version}.exe"));
    let mut cmd = std::process::Command::new("curl");
    cmd.args([
        "-sS",
        "-L",
        "--max-time",
        "600",
        "-H",
        &format!("User-Agent: {UA}"),
        "-o",
        &dest.to_string_lossy(),
        url,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().map_err(|e| format!("下载失败：{e}"))?;
    if !out.status.success() {
        return Err(format!(
            "下载失败：{}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let got = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if expect_size > 0 && got != expect_size {
        return Err(format!("文件大小不符：期望 {expect_size}，实际 {got}"));
    }
    Ok(dest.to_string_lossy().to_string())
}

/// 写一个延迟替换脚本并退出进程。
///
/// 脚本逻辑：等 2 秒（让本进程真正退出）→ 备份旧 exe 为 `.old` → 覆盖 → 启动新 exe → 删脚本。
/// 用 `%~dp0` 定位自身所在目录，绿色版移动后也能用。
pub fn apply_and_restart(app: &tauri::AppHandle, new_exe: &str) -> Result<(), String> {
    let current = crate::platform::current_exe();
    if current.is_empty() {
        return Err("拿不到当前 exe 路径".into());
    }
    let dir = std::env::temp_dir().join("Desop-update");
    std::fs::create_dir_all(&dir).map_err(|e| format!("建临时目录失败：{e}"))?;
    let bat = dir.join("apply-update.bat");
    let script = format!(
        "@echo off\r\n\
         timeout /t 2 /nobreak >nul\r\n\
         if exist \"{cur}.old\" del /f /q \"{cur}.old\"\r\n\
         move /y \"{cur}\" \"{cur}.old\" >nul\r\n\
         copy /y \"{new}\" \"{cur}\" >nul\r\n\
         start \"\" \"{cur}\" --silent\r\n\
         del /f /q \"{bat}\"\r\n",
        cur = current,
        new = new_exe,
        bat = bat.to_string_lossy(),
    );
    std::fs::write(&bat, script).map_err(|e| format!("写更新脚本失败：{e}"))?;

    let bat_arg = bat.to_string_lossy().to_string();
    let mut cmd = std::process::Command::new("cmd");
    cmd.args(["/C", "start", "", "/min", &bat_arg]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd.spawn().map_err(|e| format!("启动更新脚本失败：{e}"))?;

    app.exit(0);
    Ok(())
}

// ───────────────── 命令 ─────────────────

#[tauri::command]
pub fn update_check(_app: tauri::AppHandle) -> UpdateInfo {
    // 版本单一源是 VERSION 文件，构建时由 build.rs 注入到 CARGO_PKG_VERSION
    check(env!("CARGO_PKG_VERSION"))
}

#[tauri::command]
pub fn update_download(url: String, version: String, size: u64) -> Result<String, String> {
    download(&url, &version, size)
}

#[tauri::command]
pub fn update_apply(app: tauri::AppHandle, path: String) -> Result<(), String> {
    apply_and_restart(&app, &path)
}

/// 打开 Release 页面（「查看更新说明」按钮）。不引 opener 插件，直接调系统默认浏览器。
#[tauri::command]
pub fn update_open_page(url: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_versions() {
        assert_eq!(parse_version("1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_version("v0.0.1"), Some((0, 0, 1)));
        assert_eq!(parse_version("2.0"), Some((2, 0, 0)));
        assert_eq!(parse_version("1.2.3-beta.1"), Some((1, 2, 3)));
        assert_eq!(parse_version("abc"), None);
    }

    #[test]
    fn compares_versions() {
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("1.1.0", "1.0.9"));
        assert!(!is_newer("1.0.0", "1.0.0"));
        assert!(!is_newer("0.9.9", "1.0.0"));
        // 解析不出来就不提示更新，宁可漏也不能误提示
        assert!(!is_newer("nightly", "1.0.0"));
    }

    #[test]
    fn error_info_is_not_an_update() {
        let i = UpdateInfo::error("1.0.0", "网络挂了");
        assert!(!i.has_update);
        assert_eq!(i.current, "1.0.0");
        assert!(i.notes.contains("网络"));
    }
}
