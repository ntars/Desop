//! 设置窗口（M5 起承载壁纸页，M6/M7 继续长）。
//!
//! 这里**不做常驻窗口**：关掉就销毁，下次从托盘/命令行再开。
//! 常驻会把「设置」也算进 layers 的 z-order 排序里，跟菜单栏抢焦点，得不偿失。

use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "settings";

/// 打开（或聚焦）设置窗口。
pub fn open(app: &AppHandle) -> tauri::Result<()> {
    open_page(app, None)
}

/// 打开设置窗口并指定起始页（`Some("wizard")` 走首次运行向导）。
///
/// 窗口已存在时不能重建，用 `eval` 通知前端切页——前端监听 `desop:goto` 事件。
pub fn open_page(app: &AppHandle, page: Option<&str>) -> tauri::Result<()> {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
        if let Some(p) = page {
            let js =
                format!("window.dispatchEvent(new CustomEvent('desop:goto',{{detail:'{p}'}}))");
            let _ = win.eval(&js);
        }
        return Ok(());
    }

    let url = match page {
        Some(p) => WebviewUrl::App(format!("index.html?page={p}").into()),
        None => WebviewUrl::App("index.html".into()),
    };
    let win = WebviewWindowBuilder::new(app, LABEL, url)
        .title("Desop 设置")
        .inner_size(980.0, 660.0)
        .min_inner_size(820.0, 560.0)
        .center()
        .decorations(true)
        .resizable(true)
        .build()?;
    tracing::info!("设置窗口已打开");
    let _ = win.set_focus();
    Ok(())
}

/// 前端按钮用：打开设置窗口。
#[tauri::command]
pub fn settings_open(app: AppHandle) -> Result<(), String> {
    open(&app).map_err(|e| e.to_string())
}

/// 前端按钮用：关闭设置窗口。
#[tauri::command]
pub fn settings_close(app: AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window(LABEL) {
        win.close().map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn close(app: &AppHandle) {
    if let Some(win) = app.get_webview_window(LABEL) {
        let _ = win.close();
    }
}
