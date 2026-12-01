//! 全局快捷键映射（T-M4-11）：把配置里的字符串翻译成 `RegisterHotKey` 的参数。
//!
//! 纯逻辑：虚拟键码与修饰符位都是 Win32 常量值，但不依赖 `windows` crate，
//! 这样 macOS 上也能测。

use serde::{Deserialize, Serialize};

/// 收到动作时的回调（win32 热键线程调用）。
pub type Dispatch = Box<dyn Fn(&str) + Send + 'static>;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
pub const MOD_NOREPEAT: u32 = 0x4000;

/// 一条快捷键绑定。`action` 是 Desop 内部动作名，不是键名。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub action: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub win: bool,
    /// `A`–`Z` / `0`–`9` / `F1`–`F12` / `Space` / `Left` `Right` `Up` `Down` / `Tab` / `Escape` / `Enter`
    pub key: String,
}

impl Binding {
    pub fn new(action: &str, key: &str) -> Self {
        Self {
            action: action.to_string(),
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key: key.to_string(),
        }
    }

    pub fn with_ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    pub fn with_alt(mut self) -> Self {
        self.alt = true;
        self
    }

    /// 人类可读：`Ctrl+Alt+Space`。
    pub fn describe(&self) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if self.ctrl {
            parts.push("Ctrl");
        }
        if self.alt {
            parts.push("Alt");
        }
        if self.shift {
            parts.push("Shift");
        }
        if self.win {
            parts.push("Win");
        }
        let mut s = parts.join("+");
        if !s.is_empty() {
            s.push('+');
        }
        s.push_str(&self.key);
        s
    }

    /// 修饰符位（含 `MOD_NOREPEAT`，长按不应触发连击）。
    pub fn mod_flags(&self) -> u32 {
        let mut f = MOD_NOREPEAT;
        if self.ctrl {
            f |= MOD_CONTROL;
        }
        if self.alt {
            f |= MOD_ALT;
        }
        if self.shift {
            f |= MOD_SHIFT;
        }
        if self.win {
            f |= MOD_WIN;
        }
        f
    }
}

/// 已知动作：托盘菜单与前端设置页共用这份清单。
pub const ACTIONS: &[(&str, &str)] = &[
    ("mission_toggle", "打开/关闭调度中心"),
    ("desktop_prev", "上一个虚拟桌面"),
    ("desktop_next", "下一个虚拟桌面"),
    ("island_toggle", "显示/隐藏灵动岛"),
    ("shelf_focus", "呼出文件托盘"),
];

pub fn action_name(action: &str) -> &'static str {
    ACTIONS
        .iter()
        .find(|(a, _)| *a == action)
        .map(|(_, name)| *name)
        .unwrap_or("未知动作")
}

/// 默认绑定向导。避开系统占用：`Win+Space`（输入法）、`Alt+Tab`、`Ctrl+Alt+Del`。
pub fn default_bindings() -> Vec<Binding> {
    vec![
        Binding::new("mission_toggle", "Space")
            .with_ctrl()
            .with_alt(),
        Binding::new("desktop_prev", "Left").with_ctrl().with_alt(),
        Binding::new("desktop_next", "Right").with_ctrl().with_alt(),
        Binding::new("island_toggle", "I").with_ctrl().with_alt(),
    ]
}

/// 键名 → 虚拟键码。不认识的返回 `None`（调用方记 WARN 并跳过该条，不要整批失败）。
pub fn parse_vk(key: &str) -> Option<u32> {
    let k = key.trim();
    if k.is_empty() {
        return None;
    }
    let upper = k.to_ascii_uppercase();
    // 单字符：字母与数字
    let bytes = upper.as_bytes();
    if bytes.len() == 1 {
        let c = bytes[0];
        if c.is_ascii_uppercase() {
            return Some(c as u32);
        }
        if c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    // F1–F24
    if let Some(rest) = upper.strip_prefix('F') {
        if let Ok(n) = rest.parse::<u32>() {
            if (1..=24).contains(&n) {
                return Some(0x70 + n - 1);
            }
        }
    }
    Some(match upper.as_str() {
        "SPACE" => 0x20,
        "TAB" => 0x09,
        "ENTER" | "RETURN" => 0x0D,
        "ESC" | "ESCAPE" => 0x1B,
        "BACKSPACE" => 0x08,
        "LEFT" => 0x25,
        "UP" => 0x26,
        "RIGHT" => 0x27,
        "DOWN" => 0x28,
        "HOME" => 0x24,
        "END" => 0x23,
        "PAGEUP" | "PGUP" => 0x21,
        "PAGEDOWN" | "PGDN" => 0x22,
        "INSERT" => 0x2D,
        "DELETE" | "DEL" => 0x2E,
        "`" | "BACKQUOTE" => 0xC0,
        "-" | "MINUS" => 0xBD,
        "=" | "EQUAL" => 0xBB,
        "[" => 0xDB,
        "]" => 0xDD,
        ";" => 0xBA,
        "'" => 0xDE,
        "," => 0xBC,
        "." => 0xBE,
        "/" => 0xBF,
        "\\" => 0xDC,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_all_parse() {
        for b in default_bindings() {
            assert!(
                parse_vk(&b.key).is_some(),
                "默认绑定 {} 的键解析失败",
                b.describe()
            );
            assert!(
                ACTIONS.iter().any(|(a, _)| *a == b.action),
                "未知动作 {}",
                b.action
            );
        }
    }

    #[test]
    fn describe_is_stable() {
        let b = Binding::new("mission_toggle", "Space")
            .with_ctrl()
            .with_alt();
        assert_eq!(b.describe(), "Ctrl+Alt+Space");
        assert_eq!(Binding::new("x", "F5").describe(), "F5");
    }

    #[test]
    fn mod_flags_include_norepeat() {
        let b = Binding::new("x", "A").with_ctrl();
        assert_eq!(b.mod_flags(), MOD_NOREPEAT | MOD_CONTROL);
        assert_eq!(Binding::new("x", "A").mod_flags(), MOD_NOREPEAT);
    }

    #[test]
    fn parse_vk_covers_letters_digits_function_keys_and_named() {
        assert_eq!(parse_vk("a"), Some(0x41));
        assert_eq!(parse_vk("Z"), Some(0x5A));
        assert_eq!(parse_vk("7"), Some(0x37));
        assert_eq!(parse_vk("F1"), Some(0x70));
        assert_eq!(parse_vk("f12"), Some(0x7B));
        assert_eq!(parse_vk("Space"), Some(0x20));
        assert_eq!(parse_vk("Left"), Some(0x25));
        assert_eq!(parse_vk("escape"), Some(0x1B));
    }

    #[test]
    fn parse_vk_rejects_garbage() {
        assert_eq!(parse_vk(""), None);
        assert_eq!(parse_vk("F25"), None);
        assert_eq!(parse_vk("Hyper"), None);
        assert_eq!(parse_vk("AB"), None);
    }

    #[test]
    fn bindings_roundtrip_through_json() {
        let b = default_bindings();
        let s = serde_json::to_string(&b).unwrap();
        let back: Vec<Binding> = serde_json::from_str(&s).unwrap();
        assert_eq!(b, back);
    }
}
