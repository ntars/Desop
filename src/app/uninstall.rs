//! 卸载不留痕（T-M7-06 / R-DES-22）。
//!
//! 手册的检查清单是五条命令，这里把每一条变成一步可执行、可回报的操作：
//!
//! | 目标 | 位置 |
//! |---|---|
//! | 注册表 | `HKCU\Software\Desop`（自启项另在 `Run` 下） |
//! | 任务计划 | `Desop` |
//! | 启动文件夹 | `%APPDATA%\...\Startup\Desop.lnk` |
//! | 右键菜单 | `HKCU\Software\Classes\{*|Directory|Directory\Background}\shell\Desop` |
//! | 配置 | `%APPDATA%\cn.ntars.desop` 与 `%APPDATA%\Desop` |
//! | 缓存 | `%LOCALAPPDATA%\cn.ntars.desop` 与 `%LOCALAPPDATA%\Desop` |
//! | 开始菜单 | `%APPDATA%\...\Programs\Desop` |
//!
//! 设计原则：**每步独立**。某一步失败（比如任务计划被策略禁用）不影响其它步，
//! 结果逐条回报给界面，用户能看到「还剩什么没清掉」，而不是一句「卸载失败」。

use serde::Serialize;
use tauri::Manager;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub target: String,
    pub ok: bool,
    pub note: String,
}

impl Step {
    fn ok(target: impl Into<String>, note: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            ok: true,
            note: note.into(),
        }
    }

    fn fail(target: impl Into<String>, note: impl Into<String>) -> Self {
        Self {
            target: target.into(),
            ok: false,
            note: note.into(),
        }
    }
}

fn rm_dir(path: &std::path::Path, step: &mut Vec<Step>) {
    let label = path.to_string_lossy().to_string();
    if !path.exists() {
        step.push(Step::ok(label, "不存在"));
        return;
    }
    match std::fs::remove_dir_all(path) {
        Ok(()) => step.push(Step::ok(label, "已删除")),
        Err(e) => step.push(Step::fail(label, format!("删除失败：{e}"))),
    }
}

fn rm_file(path: &std::path::Path, step: &mut Vec<Step>) {
    let label = path.to_string_lossy().to_string();
    match std::fs::remove_file(path) {
        Ok(()) => step.push(Step::ok(label, "已删除")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => step.push(Step::ok(label, "不存在")),
        Err(e) => step.push(Step::fail(label, format!("删除失败：{e}"))),
    }
}

/// 待清理的目录清单。单独抽出来便于测试与文档对齐。
pub fn dir_targets(app: &tauri::AppHandle) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for d in [
        app.path().app_config_dir().ok(),
        app.path().app_data_dir().ok(),
        app.path().app_local_data_dir().ok(),
    ]
    .into_iter()
    .flatten()
    {
        out.push(d);
    }
    // 兼容「按产品名而不是 identifier 建目录」的老版本
    if let Ok(roaming) = std::env::var("APPDATA") {
        out.push(std::path::Path::new(&roaming).join("Desop"));
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        out.push(std::path::Path::new(&local).join("Desop"));
    }
    out.sort();
    out.dedup();
    out
}

/// 开始菜单里的程序组目录。
pub fn start_menu_dir() -> Option<std::path::PathBuf> {
    let roaming = std::env::var("APPDATA").ok()?;
    Some(
        std::path::Path::new(&roaming)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Desop"),
    )
}

/// 真正执行清理。返回每一步的结果（顺序即执行顺序）。
pub fn purge(app: &tauri::AppHandle) -> Vec<Step> {
    let mut steps = Vec::new();

    // 1) 自启三种，全清
    match crate::platform::autostart_apply("off", "") {
        Ok(active) => {
            if active.is_empty() {
                steps.push(Step::ok("自启项", "注册表 / 任务计划 / 启动文件夹均已清除"));
            } else {
                steps.push(Step::fail("自启项", format!("仍残留：{active:?}")));
            }
        }
        Err(e) => steps.push(Step::fail("自启项", format!("{e:#}"))),
    }

    // 2) 右键菜单三条动词
    match crate::platform::shellmenu_uninstall() {
        Ok(()) => steps.push(Step::ok("资源管理器右键菜单", "已移除")),
        Err(e) => steps.push(Step::fail("资源管理器右键菜单", format!("{e:#}"))),
    }

    // 3) 注册表根键
    match crate::platform::registry_purge_key("Desop") {
        Ok(()) => steps.push(Step::ok(r"HKCU\Software\Desop", "已清除")),
        Err(e) => steps.push(Step::fail(r"HKCU\Software\Desop", format!("{e:#}"))),
    }

    // 4) 配置 / 缓存目录
    for dir in dir_targets(app) {
        rm_dir(&dir, &mut steps);
    }

    // 5) 开始菜单
    if let Some(sm) = start_menu_dir() {
        rm_dir(&sm, &mut steps);
    }

    // 6) 卸载自己时的残留：临时文件
    if let Ok(cfg) = app.path().app_config_dir() {
        rm_file(&cfg.with_extension("json.tmp"), &mut steps);
    }

    steps
}

/// 只检查不删除（R-DES-22 的自检，给「卸载前预览」用）。
pub fn inspect(app: &tauri::AppHandle) -> Vec<Step> {
    let mut steps = Vec::new();
    let active = crate::platform::autostart_state();
    steps.push(Step {
        target: "自启项".into(),
        ok: active.is_empty(),
        note: if active.is_empty() {
            "无".into()
        } else {
            format!("存在：{active:?}")
        },
    });
    let menu = crate::platform::shellmenu_installed();
    steps.push(Step {
        target: "资源管理器右键菜单".into(),
        ok: menu.is_none(),
        note: menu.unwrap_or_else(|| "未注册".into()),
    });
    for dir in dir_targets(app) {
        let exists = dir.exists();
        steps.push(Step {
            target: dir.to_string_lossy().to_string(),
            ok: !exists,
            note: if exists { "存在" } else { "不存在" }.into(),
        });
    }
    if let Some(sm) = start_menu_dir() {
        let exists = sm.exists();
        steps.push(Step {
            target: sm.to_string_lossy().to_string(),
            ok: !exists,
            note: if exists { "存在" } else { "不存在" }.into(),
        });
    }
    steps
}

#[tauri::command]
pub fn uninstall_inspect(app: tauri::AppHandle) -> Vec<Step> {
    inspect(&app)
}

#[tauri::command]
pub fn uninstall_purge(app: tauri::AppHandle) -> Vec<Step> {
    purge(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_reports_are_serializable() {
        let s = Step::ok("x", "y");
        assert_eq!(
            serde_json::to_string(&s).unwrap(),
            r#"{"target":"x","ok":true,"note":"y"}"#
        );
    }

    #[test]
    fn start_menu_dir_is_under_programs() {
        std::env::set_var("APPDATA", r"C:\Users\x\AppData\Roaming");
        let d = start_menu_dir().unwrap();
        let s = d.to_string_lossy();
        assert!(s.contains("Start Menu"), "{s}");
        assert!(s.ends_with("Desop"), "{s}");
    }

    #[test]
    fn rm_file_tolerates_missing() {
        let mut steps = Vec::new();
        rm_file(std::path::Path::new("/definitely/not/here.tmp"), &mut steps);
        assert!(steps[0].ok);
        assert_eq!(steps[0].note, "不存在");
    }
}
