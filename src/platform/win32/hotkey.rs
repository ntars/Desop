//! 全局快捷键与键盘模拟（T-M4-11 / T-M4-10）。
//!
//! `RegisterHotKey` 绑在**线程**上而不是窗口上（`hWnd = NULL`）：我们不需要窗口，
//! 只需要一个带消息泵的线程。线程一直活着直到进程退出——配置改动通过重启生效，
//! 这在托盘菜单里写清楚了（`TODO.md` 记了「热更新绑定」）。

use anyhow::Result;
use std::sync::atomic::{AtomicBool, Ordering};
use tracing::{info, warn};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, SendInput, HOT_KEY_MODIFIERS, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT,
    KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_LWIN, VK_MENU,
};
use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, MSG, WM_HOTKEY, WM_QUIT};

/// 一个待注册的热键。
#[derive(Debug, Clone)]
pub struct HotkeySet {
    pub id: i32,
    pub mods: u32,
    pub vk: u32,
    pub action: String,
}

/// 收到 `WM_HOTKEY` 时的回调。参数是 `action`。
pub type Dispatch = Box<dyn Fn(&str) + Send + 'static>;

static STARTED: AtomicBool = AtomicBool::new(false);

/// 起热键线程。重复调用直接返回（一个进程只需要一个热键线程）。
pub fn spawn(specs: Vec<HotkeySet>, dispatch: Dispatch) -> Result<()> {
    if specs.is_empty() {
        return Ok(());
    }
    if STARTED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    std::thread::Builder::new()
        .name("desop-hotkeys".into())
        .spawn(move || run(specs, dispatch))
        .map_err(|e| anyhow::anyhow!("热键线程创建失败：{e}"))?;
    Ok(())
}

fn run(specs: Vec<HotkeySet>, dispatch: Dispatch) {
    let mut registered = Vec::new();
    for s in &specs {
        // SAFETY: hWnd 为 NULL，热键投递到调用线程的消息队列。
        let ok = unsafe { RegisterHotKey(None, s.id, HOT_KEY_MODIFIERS(s.mods), s.vk) };
        if ok.is_ok() {
            registered.push(s.action.clone());
            info!(action = %s.action, id = s.id, "全局快捷键已注册");
        } else {
            // 被别的程序占了：跳过这一条，不要拖垮其它绑定
            warn!(action = %s.action, id = s.id, "全局快捷键注册失败（可能被占用）");
        }
    }
    if registered.is_empty() {
        STARTED.store(false, Ordering::SeqCst);
        return;
    }

    let mut msg = MSG::default();
    loop {
        // SAFETY: 只取本线程队列；GetMessageW 返回 0 表示 WM_QUIT，-1 表示错误。
        let r = unsafe { GetMessageW(&mut msg, None, 0, 0) };
        if r.0 <= 0 {
            break;
        }
        if msg.message == WM_HOTKEY {
            let id = msg.wParam.0 as i32;
            if let Some(s) = specs.iter().find(|s| s.id == id) {
                dispatch(&s.action);
            }
        } else if msg.message == WM_QUIT {
            break;
        }
    }
    STARTED.store(false, Ordering::SeqCst);
    info!("热键线程退出");
}

/// 虚拟桌面方向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopDir {
    Prev,
    Next,
}

fn key_input(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up {
                    KEYEVENTF_KEYUP
                } else {
                    KEYBD_EVENT_FLAGS(0)
                },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

/// 用 `Win+Ctrl+←/→` 切虚拟桌面。
///
/// 手册 §4.5 的结论：`IVirtualDesktopManagerInternal` 的 IID 随 Windows 版本变化，
/// 模拟按键二十年不会坏。Win+Ctrl+方向键是系统自带且用户可感知的组合。
pub fn switch_desktop(dir: DesktopDir) -> Result<()> {
    let arrow = match dir {
        DesktopDir::Prev => 0x25u16, // VK_LEFT
        DesktopDir::Next => 0x27u16, // VK_RIGHT
    };
    let inputs = [
        key_input(VK_LWIN, false),
        key_input(VK_CONTROL, false),
        key_input(VIRTUAL_KEY(arrow), false),
        key_input(VIRTUAL_KEY(arrow), true),
        key_input(VK_CONTROL, true),
        key_input(VK_LWIN, true),
    ];
    // SAFETY: 数组长度与 cbSize 一致；SendInput 只读这块内存。
    let sent = unsafe { SendInput(&inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        anyhow::bail!("SendInput 只被接受 {sent}/{} 个事件", inputs.len());
    }
    info!(?dir, "切换虚拟桌面");
    Ok(())
}

/// 按住一瞬 Alt+Tab（备用能力：调度中心不可用时的退化选择）。
pub fn alt_tab(shift: bool) -> Result<()> {
    let mut inputs = vec![
        key_input(VK_MENU, false),
        key_input(VK_CONTROL, false), // 占位，稍后剔除
    ];
    inputs.clear();
    let mut v = vec![key_input(VK_MENU, false)];
    if shift {
        v.push(key_input(VIRTUAL_KEY(0x10), false));
    }
    v.push(key_input(VIRTUAL_KEY(0x09), false));
    v.push(key_input(VIRTUAL_KEY(0x09), true));
    if shift {
        v.push(key_input(VIRTUAL_KEY(0x10), true));
    }
    v.push(key_input(VK_MENU, true));
    // SAFETY: 同上，长度与元素类型一致。
    let sent = unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != v.len() {
        anyhow::bail!("SendInput 只被接受 {sent}/{} 个事件", v.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_input_marks_keyup() {
        let down = key_input(VIRTUAL_KEY(0x41), false);
        let up = key_input(VIRTUAL_KEY(0x41), true);
        assert_eq!(down.r#type, INPUT_KEYBOARD);
        // 直接读联合体字段：windows-rs 把 KEYBDINPUT 暴露为 ki
        assert_eq!(down.Anonymous.ki.wVk, VIRTUAL_KEY(0x41));
        assert_eq!(up.Anonymous.ki.dwFlags, KEYEVENTF_KEYUP);
        assert_eq!(down.Anonymous.ki.dwFlags, KEYBD_EVENT_FLAGS(0));
    }
}
