//! 窗口编排（手册 §2.3 / T-M1-02）。
//!
//! 所有部件窗口的创建、层级登记、销毁都必须经过这里，业务代码不许自己 `WindowBuilder`。

use anyhow::Result;
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};

/// 窗口层级，从底到顶（手册 §2.3）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Layer {
    /// 壁纸层：SetParent 到 WorkerW，位于桌面图标之下
    Wallpaper = 0,
    /// 小组件层：普通置底窗口，位于图标之上
    Widgets = 1,
    /// Dock 层
    Dock = 2,
    /// 顶部菜单栏
    Menubar = 3,
    /// 灵动岛：TOPMOST
    Island = 4,
    /// 调度中心：全屏覆盖层，建在最上面（但初始隐藏）
    Mission = 5,
}

impl Layer {
    /// 创建顺序：由底到顶，保证 z-order 一次到位。
    pub const ORDER: [Layer; 6] = [
        Layer::Wallpaper,
        Layer::Widgets,
        Layer::Dock,
        Layer::Menubar,
        Layer::Island,
        Layer::Mission,
    ];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedWindow {
    pub label: String,
    pub layer: Layer,
    /// 平台窗口句柄（Windows 上为 HWND as isize）
    pub hwnd: isize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrchestratorState {
    pub windows: Vec<ManagedWindow>,
}

pub struct Orchestrator {
    state: RwLock<OrchestratorState>,
}

impl Orchestrator {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(OrchestratorState::default()),
        }
    }

    /// 登记窗口；同 label 覆盖（重复创建不产生孤儿）。
    pub fn register(&self, label: impl Into<String>, layer: Layer, hwnd: isize) {
        let label = label.into();
        let mut st = self.state.write();
        if let Some(w) = st.windows.iter_mut().find(|w| w.label == label) {
            w.layer = layer;
            w.hwnd = hwnd;
            return;
        }
        st.windows.push(ManagedWindow { label, layer, hwnd });
    }

    pub fn unregister(&self, label: &str) -> Option<ManagedWindow> {
        let mut st = self.state.write();
        let idx = st.windows.iter().position(|w| w.label == label)?;
        Some(st.windows.remove(idx))
    }

    /// 按层级从底到顶排序后的快照（z-order 期望顺序）。
    pub fn ordered(&self) -> Vec<ManagedWindow> {
        let mut v = self.state.read().windows.clone();
        v.sort_by_key(|w| (w.layer, w.label.clone()));
        v
    }

    pub fn get(&self, label: &str) -> Option<ManagedWindow> {
        self.state
            .read()
            .windows
            .iter()
            .find(|w| w.label == label)
            .cloned()
    }

    pub fn len(&self) -> usize {
        self.state.read().windows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// 创建顺序表（供单测断言，避免测试依赖窗口运行时）。
    pub fn plan() -> &'static [Layer] {
        &Layer::ORDER
    }

    /// 按 ORDER 从底到顶逐个创建；非 Windows 平台只打日志。
    pub fn spawn_all(&self, app: &tauri::AppHandle) -> Result<()> {
        #[cfg(not(windows))]
        let _ = app;
        for layer in Layer::ORDER {
            match layer {
                #[cfg(windows)]
                Layer::Wallpaper => self.spawn_wallpaper(app)?,
                #[cfg(windows)]
                Layer::Widgets => self.spawn_widgets(app)?,
                #[cfg(windows)]
                Layer::Menubar => self.spawn_menubar(app)?,
                #[cfg(windows)]
                Layer::Dock => self.spawn_dock(app)?,
                #[cfg(windows)]
                Layer::Island => self.spawn_island(app)?,
                #[cfg(windows)]
                Layer::Mission => self.spawn_mission(app)?,
                #[allow(unreachable_patterns)]
                _ => tracing::debug!(?layer, "该层尚未实现，跳过"),
            }
        }
        Ok(())
    }

    /// T-M1-03：创建壁纸探针窗口并嵌入桌面层。
    #[cfg(windows)]
    fn spawn_wallpaper(&self, app: &tauri::AppHandle) -> Result<()> {
        use tauri::{WebviewUrl, WebviewWindowBuilder};

        // 尺寸按主屏逻辑尺寸铺满（不是 1024×768 探针尺寸），
        // 因为 M5 起这个窗口真的在渲染壁纸，留白会露出桌面底色。
        let (sw, sh, _scale) = crate::platform::win32::window_mgmt::primary_screen_logical()
            .unwrap_or((1920.0, 1080.0, 1.0));
        let win = WebviewWindowBuilder::new(app, "wallpaper", WebviewUrl::App("index.html".into()))
            .title("Desop Wallpaper")
            .inner_size(sw, sh)
            .position(0.0, 0.0)
            .decorations(false)
            .skip_taskbar(true)
            .focused(false)
            .resizable(false)
            .shadow(false)
            .transparent(true)
            .build()?;
        // T-M6-10：Per-Monitor DPI V2 下，窗口跨屏或用户改缩放时系统发
        // `WM_DPICHANGED` 并给出「建议矩形」；tao 把它转成 ScaleFactorChanged，
        // 其中 new_inner_size 就是建议尺寸。照它重设，文字/边缘才不会糊。
        {
            let w = win.clone();
            win.on_window_event(move |e| {
                if let tauri::WindowEvent::ScaleFactorChanged { new_inner_size, .. } = e {
                    let _ = w.set_size(*new_inner_size);
                }
            });
        }
        let hwnd = win.hwnd()?;
        let handle = crate::platform::WindowHandle(hwnd.0 as isize);

        crate::platform::win32::fullscreen::set_self_window(handle);
        crate::platform::desktop_layer().embed(handle)?;
        crate::platform::win32::desktop_embed::spawn_reembed_watchdog();
        self.register("wallpaper", Layer::Wallpaper, handle.0);
        tracing::info!("壁纸探针窗口已创建并嵌入桌面层");
        Ok(())
    }

    /// T-M2-01/11：按配置位置放置 Dock 窗口，压到 z-order 最底。
    ///
    /// 窗口几何跟着位置走：底部横排（宽 = 项数 × 步距），左右竖排（高 = 项数 × 步距）。
    /// 手册 §6.2 的度量关系由 `dock::metrics` 统一提供，这里只做像素换算。
    #[cfg(windows)]
    fn spawn_dock(&self, app: &tauri::AppHandle) -> Result<()> {
        use tauri::{WebviewUrl, WebviewWindowBuilder};

        let cfg = crate::app::config::load(app);
        let items = if cfg.dock.items.is_empty() {
            crate::parts::dock::default_items()
        } else {
            cfg.dock.items.clone()
        };
        let m = crate::parts::dock::metrics(cfg.dock.clamped_icon_size());
        let (sw, sh, _scale) = crate::platform::win32::window_mgmt::primary_screen_logical()?;

        // 项数 × 步距 + 左右留白；至少留 320 逻辑像素，免得项少时按钮被裁
        let strip = (items.len() as f64 * (m.icon + m.gap) as f64 + 32.0).max(160.0);
        let bar_h = m.bar_height as f64 + 8.0;
        let edge = 8.0;

        let (w, h, x, y) = match cfg.dock.position.as_str() {
            "left" => (bar_h, strip.max(320.0), edge, ((sh - strip) / 2.0).max(0.0)),
            "right" => (
                bar_h,
                strip.max(320.0),
                (sw - bar_h - edge).max(0.0),
                ((sh - strip) / 2.0).max(0.0),
            ),
            _ => (
                strip.max(320.0),
                bar_h,
                ((sw - strip) / 2.0).max(0.0),
                (sh - bar_h - edge).max(0.0),
            ),
        };

        let win = WebviewWindowBuilder::new(app, "dock", WebviewUrl::App("index.html".into()))
            .title("Desop Dock")
            .inner_size(w, h)
            .position(x, y)
            .decorations(false)
            .skip_taskbar(true)
            .focused(false)
            .resizable(false)
            .shadow(false)
            .build()?;
        // T-M6-10：Per-Monitor DPI V2 下，窗口跨屏或用户改缩放时系统发
        // `WM_DPICHANGED` 并给出「建议矩形」；tao 把它转成 ScaleFactorChanged，
        // 其中 new_inner_size 就是建议尺寸。照它重设，文字/边缘才不会糊。
        {
            let w = win.clone();
            win.on_window_event(move |e| {
                if let tauri::WindowEvent::ScaleFactorChanged { new_inner_size, .. } = e {
                    let _ = w.set_size(*new_inner_size);
                }
            });
        }
        let hwnd = win.hwnd()?;
        let handle = crate::platform::WindowHandle(hwnd.0 as isize);
        crate::platform::win32::window_mgmt::send_to_bottom(handle)?;

        // T-M2-12：仅「全屏时自动隐藏」需要后端判定，结果用事件推给前端
        if cfg.dock.auto_hide == "fullscreen" {
            spawn_fullscreen_watch(app.clone(), handle);
        }

        self.register("dock", Layer::Dock, handle.0);
        tracing::info!(?w, ?h, ?x, ?y, position = %cfg.dock.position, "Dock 窗口已创建");
        Ok(())
    }

    /// T-M3-08：小组件用**一个**覆盖全屏的透明窗口承载，点击区域由 `SetWindowRgn` 裁成组件并集。
    #[cfg(windows)]
    fn spawn_widgets(&self, app: &tauri::AppHandle) -> Result<()> {
        use tauri::{WebviewUrl, WebviewWindowBuilder};

        let cfg = crate::app::config::load(app);
        if !cfg.widgets.enabled {
            tracing::info!("小组件功能已关闭，跳过窗口创建");
            return Ok(());
        }
        let (sw, sh, _scale) = crate::platform::win32::window_mgmt::primary_screen_logical()?;

        let win = WebviewWindowBuilder::new(app, "widgets", WebviewUrl::App("index.html".into()))
            .title("Desop Widgets")
            .inner_size(sw, sh)
            .position(0.0, 0.0)
            .decorations(false)
            .skip_taskbar(true)
            .focused(false)
            .resizable(false)
            .shadow(false)
            .transparent(true)
            .build()?;
        // T-M6-10：Per-Monitor DPI V2 下，窗口跨屏或用户改缩放时系统发
        // `WM_DPICHANGED` 并给出「建议矩形」；tao 把它转成 ScaleFactorChanged，
        // 其中 new_inner_size 就是建议尺寸。照它重设，文字/边缘才不会糊。
        {
            let w = win.clone();
            win.on_window_event(move |e| {
                if let tauri::WindowEvent::ScaleFactorChanged { new_inner_size, .. } = e {
                    let _ = w.set_size(*new_inner_size);
                }
            });
        }
        let hwnd = win.hwnd()?;
        let handle = crate::platform::WindowHandle(hwnd.0 as isize);
        crate::platform::win32::window_mgmt::send_to_bottom(handle)?;
        // 初始不接收任何鼠标事件，等前端渲染完组件后上报矩形
        crate::platform::win32::window_mgmt::set_click_region(handle, &[], 1.0)?;
        self.register("widgets", Layer::Widgets, handle.0);
        tracing::info!(sw, sh, "小组件窗口已创建");
        Ok(())
    }

    /// T-M3-01：顶部菜单栏横条，高度取自配置（20–48）。
    #[cfg(windows)]
    fn spawn_menubar(&self, app: &tauri::AppHandle) -> Result<()> {
        use tauri::{WebviewUrl, WebviewWindowBuilder};

        let cfg = crate::app::config::load(app);
        if !cfg.menubar.enabled {
            tracing::info!("菜单栏已关闭，跳过窗口创建");
            return Ok(());
        }
        let (sw, _sh, _scale) = crate::platform::win32::window_mgmt::primary_screen_logical()?;
        let h = cfg.menubar.clamped_height() as f64;

        let win = WebviewWindowBuilder::new(app, "menubar", WebviewUrl::App("index.html".into()))
            .title("Desop Menubar")
            .inner_size(sw, h)
            .position(0.0, 0.0)
            .decorations(false)
            .skip_taskbar(true)
            .focused(false)
            .resizable(false)
            .shadow(false)
            .always_on_top(true)
            .build()?;
        // T-M6-10：Per-Monitor DPI V2 下，窗口跨屏或用户改缩放时系统发
        // `WM_DPICHANGED` 并给出「建议矩形」；tao 把它转成 ScaleFactorChanged，
        // 其中 new_inner_size 就是建议尺寸。照它重设，文字/边缘才不会糊。
        {
            let w = win.clone();
            win.on_window_event(move |e| {
                if let tauri::WindowEvent::ScaleFactorChanged { new_inner_size, .. } = e {
                    let _ = w.set_size(*new_inner_size);
                }
            });
        }
        let hwnd = win.hwnd()?;
        let handle = crate::platform::WindowHandle(hwnd.0 as isize);
        self.register("menubar", Layer::Menubar, handle.0);

        // T-M3-06/07：配置要求隐藏任务栏时，启动即隐藏并挂看门狗。
        // 失败只 WARN：精简系统可能没有 Shell_TrayWnd，不该因此起不来。
        if cfg.menubar.hide_taskbar {
            match crate::platform::taskbar().hide() {
                Ok(()) => crate::parts::menubar::ensure_taskbar_watchdog(),
                Err(e) => tracing::warn!(error = %e, "按配置隐藏任务栏失败"),
            }
        }
        tracing::info!(height = h, "菜单栏窗口已创建");
        Ok(())
    }

    /// T-M4-01：顶部居中的灵动岛胶囊。
    ///
    /// 窗口尺寸按折叠态创建；展开时前端调 `part_island_resize(true)` 让窗口变大
    /// （前端自己算不了物理像素，也不该把 DPI 换算散到两处）。
    #[cfg(windows)]
    fn spawn_island(&self, app: &tauri::AppHandle) -> Result<()> {
        use tauri::{WebviewUrl, WebviewWindowBuilder};

        let cfg = crate::app::config::load(app);
        let ic = cfg.island.clone().normalized();
        if !ic.visible() {
            tracing::info!("灵动岛已关闭（enabled 或 shell 为假），跳过窗口创建");
            return Ok(());
        }
        let (sw, _sh, scale) = crate::platform::win32::window_mgmt::primary_screen_logical()?;
        let w = ic.collapsed_width as f64;
        let h = ic.collapsed_height as f64;
        let x = ((sw - w) / 2.0).max(0.0);

        let win = WebviewWindowBuilder::new(app, "island", WebviewUrl::App("index.html".into()))
            .title("Desop Island")
            .inner_size(w, h)
            .position(x, ic.top_offset as f64)
            .decorations(false)
            .skip_taskbar(true)
            .focused(false)
            .resizable(false)
            .shadow(false)
            .always_on_top(true)
            .build()?;
        // T-M6-10：Per-Monitor DPI V2 下，窗口跨屏或用户改缩放时系统发
        // `WM_DPICHANGED` 并给出「建议矩形」；tao 把它转成 ScaleFactorChanged，
        // 其中 new_inner_size 就是建议尺寸。照它重设，文字/边缘才不会糊。
        {
            let w = win.clone();
            win.on_window_event(move |e| {
                if let tauri::WindowEvent::ScaleFactorChanged { new_inner_size, .. } = e {
                    let _ = w.set_size(*new_inner_size);
                }
            });
        }
        let hwnd = win.hwnd()?;
        let handle = crate::platform::WindowHandle(hwnd.0 as isize);
        self.register("island", Layer::Island, handle.0);
        let _ = scale;

        // T-M4-04：音量 / 亮度变化轮询
        crate::parts::island::spawn_system_watch(app.clone());
        tracing::info!(w, h, "灵动岛窗口已创建");
        Ok(())
    }

    /// T-M4-09：全屏调度中心（初始隐藏，快捷键/托盘呼出）。
    ///
    /// 用「全屏 WebView 覆盖层」而不是 DWM 缩略图窗口：缩略图是 `PrintWindow` 抓的静态图，
    /// 覆盖层能直接把它们排成网格并接受拖拽/点击，交互成本最低。
    #[cfg(windows)]
    fn spawn_mission(&self, app: &tauri::AppHandle) -> Result<()> {
        use tauri::{WebviewUrl, WebviewWindowBuilder};

        let cfg = crate::app::config::load(app);
        if !cfg.mission.enabled {
            tracing::info!("调度中心已关闭，跳过窗口创建");
            return Ok(());
        }
        let (sw, sh, _scale) = crate::platform::win32::window_mgmt::primary_screen_logical()?;
        let win = WebviewWindowBuilder::new(app, "mission", WebviewUrl::App("index.html".into()))
            .title("Desop Mission Control")
            .inner_size(sw, sh)
            .position(0.0, 0.0)
            .decorations(false)
            .skip_taskbar(true)
            .focused(false)
            .resizable(false)
            .shadow(false)
            .transparent(true)
            .visible(false)
            .always_on_top(true)
            .build()?;
        let hwnd = win.hwnd()?;
        self.register("mission", Layer::Mission, hwnd.0 as isize);
        tracing::info!(sw, sh, "调度中心窗口已创建（隐藏态）");
        Ok(())
    }

    /// 销毁全部：从顶到底拆，避免壁纸层先消失导致闪烁。
    pub fn destroy_all(&self) {
        let mut st = self.state.write();
        st.windows.sort_by_key(|w| std::cmp::Reverse(w.layer));
        st.windows.clear();
    }
}

/// T-M2-12：轮询全屏状态，变化时向前端广播 `dock:fullscreen`。
///
/// 用轮询而非 `SetWinEventHook`：全屏切换的真实事件源是前台窗口变化，
/// 钩子需要额外维护一条消息循环线程，而 500ms 的轮询在这个场景下开销可忽略
/// （一次 `GetForegroundWindow` + `GetWindowRect`）。
#[cfg(windows)]
fn spawn_fullscreen_watch(app: tauri::AppHandle, handle: crate::platform::WindowHandle) {
    use tauri::{Emitter, Manager};

    std::thread::spawn(move || {
        let mut last = false;
        loop {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if app.get_webview_window("dock").is_none() {
                break;
            }
            let now = crate::platform::fullscreen_watch()
                .is_fullscreen(handle)
                .unwrap_or(false);
            if now != last {
                last = now;
                if let Err(e) = app.emit("dock:fullscreen", now) {
                    tracing::warn!("广播全屏状态失败：{e}");
                }
            }
        }
    });
}

static ORCHESTRATOR: std::sync::OnceLock<Orchestrator> = std::sync::OnceLock::new();

/// 全局编排器（进程内唯一）。
pub fn orchestrator() -> &'static Orchestrator {
    ORCHESTRATOR.get_or_init(Orchestrator::new)
}

impl Default for Orchestrator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_ordered_bottom_to_top() {
        assert!(Layer::Wallpaper < Layer::Widgets);
        assert!(Layer::Widgets < Layer::Dock);
        assert!(Layer::Dock < Layer::Menubar);
        assert!(Layer::Menubar < Layer::Island);
        let mut sorted = Layer::ORDER.to_vec();
        sorted.sort();
        assert_eq!(sorted.to_vec(), Layer::ORDER.to_vec());
    }

    #[test]
    fn three_windows_have_correct_z_order() {
        let o = Orchestrator::new();
        o.register("island", Layer::Island, 0x30);
        o.register("wallpaper", Layer::Wallpaper, 0x10);
        o.register("dock", Layer::Dock, 0x20);

        let ordered = o.ordered();
        assert_eq!(ordered.len(), 3);
        assert_eq!(ordered[0].label, "wallpaper");
        assert_eq!(ordered[1].label, "dock");
        assert_eq!(ordered[2].label, "island");
    }

    #[test]
    fn register_same_label_overwrites() {
        let o = Orchestrator::new();
        o.register("dock", Layer::Dock, 1);
        o.register("dock", Layer::Dock, 2);
        assert_eq!(o.len(), 1);
        assert_eq!(o.get("dock").unwrap().hwnd, 2);
    }

    #[test]
    fn unregister_and_destroy_all() {
        let o = Orchestrator::new();
        o.register("a", Layer::Dock, 1);
        o.register("b", Layer::Widgets, 2);
        assert!(o.unregister("a").is_some());
        assert_eq!(o.len(), 1);
        o.destroy_all();
        assert!(o.is_empty());
    }

    #[test]
    fn plan_covers_every_layer_once() {
        let plan = Orchestrator::plan();
        assert_eq!(plan.len(), Layer::ORDER.len());
        let mut sorted = plan.to_vec();
        sorted.sort();
        assert_eq!(sorted, Layer::ORDER.to_vec());
    }
}
