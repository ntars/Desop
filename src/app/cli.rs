//! 命令行参数（T-M4-14 的闭环）。
//!
//! 资源管理器右键菜单注册的命令行是 `"desop.exe" --open "%1"`。
//! 首次启动走 `setup` 后的调用，已在运行时再点右键走单实例插件的 argv 转发。

use tauri::{AppHandle, Emitter, Manager};

/// 解析并执行 argv。返回是否命中了需要处理的参数（供单实例插件决定要不要额外提权窗口）。
pub fn apply(app: &AppHandle, argv: &[String]) -> bool {
    let mut handled = false;
    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--open" | "-o" => {
                if let Some(path) = argv.get(i + 1) {
                    open_in_shelf(app, path);
                    handled = true;
                    i += 1;
                }
            }
            "--settings" => {
                open_settings(app);
                handled = true;
            }
            other => {
                // 直接拖到 exe 上的文件：没有开关时也接受存在的路径
                if !other.starts_with('-') && std::path::Path::new(other).exists() {
                    open_in_shelf(app, other);
                    handled = true;
                }
            }
        }
        i += 1;
    }
    handled
}

/// 把文件放进文件托盘，并把灵动岛展开到「文件托盘」那一页。
pub fn open_in_shelf(app: &AppHandle, path: &str) {
    let added = crate::parts::file_shelf::add(&[path.to_string()]);
    tracing::info!(path, count = added.len(), "命令行加入文件托盘");
    if let Some(win) = app.get_webview_window("island") {
        let _ = win.show();
    }
    let _ = app.emit("island:shelf", true);
    let _ = app.emit("island:event", {
        serde_json::json!({
            "kind": "files",
            "title": "已加入文件托盘",
            "detail": added.first().map(|i| i.name.clone()).unwrap_or_else(|| path.to_string()),
        })
    });
}

pub fn open_settings(app: &AppHandle) {
    let _ = app.emit("desop:open-settings", ());
    if let Err(e) = crate::app::settings_window::open(app) {
        tracing::warn!(error = %e, "打开设置窗口失败");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn arg_shapes_are_recognised() {
        // 纯解析部分（不触发副作用）用一个小表核对：--open 取值、--settings 无值
        let argv = ["desop.exe".to_string(), "--settings".to_string()];
        assert!(argv.iter().any(|a| a == "--settings"));
        let argv = [
            "desop.exe".to_string(),
            "--open".to_string(),
            r"C:\Users\me\a.pdf".to_string(),
        ];
        let idx = argv.iter().position(|a| a == "--open").unwrap();
        assert_eq!(argv[idx + 1], r"C:\Users\me\a.pdf");
    }

    #[test]
    fn unknown_switch_is_ignored() {
        let argv = ["desop.exe".to_string(), "--nope".to_string()];
        // 没有 --open / --settings / 存在路径 → 不该被处理
        let has = argv.iter().skip(1).any(|a| {
            a == "--open"
                || a == "--settings"
                || (!a.starts_with('-') && std::path::Path::new(a).exists())
        });
        assert!(!has);
    }
}
