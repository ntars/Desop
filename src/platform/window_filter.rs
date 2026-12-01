//! 调度中心的窗口筛选（T-M4-09）：平台无关的判定。
//!
//! 枚举 `EnumWindows` 会拿到一大堆不该出现的窗口：工具窗口、被 DWM 隐藏的 UWP 壳、
//! 有 owner 的对话框、以及 Desop 自己。判定逻辑单独放这里，win32 侧只负责填字段。

/// 一个候选窗口的原始属性（都在 win32 侧一次性取到）。
#[derive(Debug, Clone, Default)]
pub struct WindowMeta {
    pub title: String,
    pub class: String,
    pub pid: u32,
    pub visible: bool,
    pub minimized: bool,
    pub has_owner: bool,
    pub tool_window: bool,
    /// `DWMWA_CLOAKED` 非 0：UWP 应用被挂起时窗口仍然存在但不可见。
    pub cloaked: bool,
    pub width: i32,
    pub height: i32,
}

/// `own_pid` 为本进程 pid：Desop 自己的所有窗口（Dock/菜单栏/岛/小组件）都不该出现在调度中心。
pub fn should_list(m: &WindowMeta, own_pid: u32) -> bool {
    if m.pid == 0 || m.pid == own_pid {
        return false;
    }
    if !m.visible || m.cloaked {
        return false;
    }
    if m.title.trim().is_empty() {
        return false;
    }
    if m.has_owner || m.tool_window {
        return false;
    }
    // 最小化窗口的宽高可能是 0（有的程序把窗口缩成 0×0），但仍然要列出来——
    // 调度中心对它显示「图标 + 标题」而不是缩略图。
    if !m.minimized && (m.width <= 0 || m.height <= 0) {
        return false;
    }
    true
}

/// 排序：未最小化在前，其次按标题。稳定的展示顺序比「系统给的 Z 序」可读。
pub fn sort_for_display<T, F>(items: &mut [T], key: F)
where
    F: Fn(&T) -> (bool, &str),
{
    items.sort_by(|a, b| {
        let (ma, ta) = key(a);
        let (mb, tb) = key(b);
        ma.cmp(&mb)
            .then_with(|| ta.to_lowercase().cmp(&tb.to_lowercase()))
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SELF: u32 = 4242;

    fn meta() -> WindowMeta {
        WindowMeta {
            title: "文档 - 记事本".into(),
            class: "Notepad".into(),
            pid: 100,
            visible: true,
            minimized: false,
            has_owner: false,
            tool_window: false,
            cloaked: false,
            width: 800,
            height: 600,
        }
    }

    #[test]
    fn normal_window_is_listed() {
        assert!(should_list(&meta(), SELF));
    }

    #[test]
    fn own_windows_are_excluded() {
        let mut m = meta();
        m.pid = SELF;
        assert!(!should_list(&m, SELF));
    }

    #[test]
    fn tool_and_owned_windows_are_excluded() {
        let mut m = meta();
        m.tool_window = true;
        assert!(!should_list(&m, SELF));

        let mut m = meta();
        m.has_owner = true;
        assert!(!should_list(&m, SELF));
    }

    #[test]
    fn cloaked_uwp_shell_is_excluded() {
        let mut m = meta();
        m.cloaked = true;
        assert!(!should_list(&m, SELF));
    }

    #[test]
    fn untitled_windows_are_excluded() {
        let mut m = meta();
        m.title = "   ".into();
        assert!(!should_list(&m, SELF));
    }

    #[test]
    fn minimized_window_is_still_listed_even_with_zero_size() {
        let mut m = meta();
        m.minimized = true;
        m.width = 0;
        m.height = 0;
        assert!(should_list(&m, SELF), "最小化窗口要显示图标+标题，不能丢");
    }

    #[test]
    fn zero_size_visible_window_is_excluded() {
        let mut m = meta();
        m.width = 0;
        assert!(!should_list(&m, SELF));
    }

    #[test]
    fn sort_puts_restored_windows_first_and_is_case_insensitive() {
        let mut v = vec![
            (true, "zebra".to_string()),
            (false, "Beta".to_string()),
            (false, "alpha".to_string()),
        ];
        sort_for_display(&mut v, |x| (x.0, x.1.as_str()));
        assert_eq!(v[0].1, "alpha");
        assert_eq!(v[1].1, "Beta");
        assert_eq!(v[2].1, "zebra");
    }
}
