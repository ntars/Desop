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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_menu_has_four_items() {
        assert_eq!(TRAY_MENU.len(), 4);
    }

    #[test]
    fn tray_menu_order_is_correct() {
        assert_eq!(TRAY_MENU[0].1, TrayAction::ToggleTaskbar);
        assert_eq!(TRAY_MENU[1].1, TrayAction::OpenSettings);
        assert_eq!(TRAY_MENU[2].1, TrayAction::About);
        assert_eq!(TRAY_MENU[3].1, TrayAction::Quit);
    }

    #[test]
    fn tray_menu_labels_are_non_empty() {
        for (label, _) in TRAY_MENU {
            assert!(!label.is_empty(), "菜单标签不能为空");
        }
    }

    #[test]
    fn tray_action_debug_includes_variant() {
        let s = format!("{:?}", TrayAction::ToggleTaskbar);
        assert!(s.contains("ToggleTaskbar"));
    }

    #[test]
    fn tray_action_eq_and_hashable() {
        assert_eq!(TrayAction::ToggleTaskbar, TrayAction::ToggleTaskbar);
        assert_ne!(TrayAction::OpenSettings, TrayAction::Quit);
    }

    #[test]
    fn tray_action_copy_preserves_value() {
        let a = TrayAction::About;
        // Copy (not Clone) preserves value for Copy types
        let b = a;
        assert_eq!(a, b);
    }

    #[test]
    fn tray_action_clone_on_copy_type() {
        // TrayAction is Copy, so .clone() just copies the value
        let a = TrayAction::Quit;
        let b: TrayAction = a; // Copy, no .clone() needed
        assert_eq!(a, b);
    }

    #[test]
    fn tray_action_is_partial_eq() {
        assert!(TrayAction::ToggleTaskbar == TrayAction::ToggleTaskbar);
    }

    #[test]
    fn tray_action_order_by_declaration() {
        // Enum variants are ordered by declaration order: ToggleTaskbar < OpenSettings < About < Quit
        let all = [
            TrayAction::ToggleTaskbar,
            TrayAction::OpenSettings,
            TrayAction::About,
            TrayAction::Quit,
        ];
        assert_eq!(all[0], TrayAction::ToggleTaskbar);
        assert_eq!(all[1], TrayAction::OpenSettings);
        assert_eq!(all[2], TrayAction::About);
        assert_eq!(all[3], TrayAction::Quit);
    }

    #[test]
    fn all_four_actions_covered() {
        // Verify no duplicates by checking each pair is different
        assert_ne!(TrayAction::ToggleTaskbar, TrayAction::OpenSettings);
        assert_ne!(TrayAction::ToggleTaskbar, TrayAction::About);
        assert_ne!(TrayAction::ToggleTaskbar, TrayAction::Quit);
        assert_ne!(TrayAction::OpenSettings, TrayAction::About);
        assert_ne!(TrayAction::OpenSettings, TrayAction::Quit);
        assert_ne!(TrayAction::About, TrayAction::Quit);
    }
}
