//! 原生消息框（T-M4-08「关于」）。不需要自绘一个窗口就能给出确定的信息。

use windows::core::PCWSTR;
use windows::Win32::UI::WindowsAndMessaging::{
    MessageBoxW, MB_ICONINFORMATION, MB_OK, MESSAGEBOX_STYLE,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 关于对话框：标题 + 版本 + 一句话定位。
pub fn about() {
    let text = format!(
        "Desop {}\r\n\r\nWindows 桌面环境替代层：Dock / 菜单栏 / 小组件 / 灵动岛 / 壁纸引擎。\r\n\r\n配置目录：%APPDATA%\\Desop",
        env!("CARGO_PKG_VERSION")
    );
    let t = wide(&text);
    let c = wide("关于 Desop");
    // SAFETY: 两个字符串都以 NUL 结尾且活到调用结束；消息框是同步模态调用。
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(t.as_ptr()),
            PCWSTR(c.as_ptr()),
            MESSAGEBOX_STYLE(MB_OK.0 | MB_ICONINFORMATION.0),
        );
    }
}
