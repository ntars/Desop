//! 系统托盘（主控入口）。R-DES-06：托盘菜单必须能恢复被隐藏的任务栏。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleTaskbar,
    OpenSettings,
    About,
    Quit,
}

pub const TRAY_MENU: &[(&str, TrayAction)] = &[
    ("显示/隐藏任务栏", TrayAction::ToggleTaskbar),
    ("设置…", TrayAction::OpenSettings),
    ("关于 Desop", TrayAction::About),
    ("退出", TrayAction::Quit),
];
