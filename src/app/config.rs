//! 配置读写。R-DES-09：写入必须原子（临时文件 + rename）。

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};
use tauri::Manager;

pub const CONFIG_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DockConfig {
    /// bottom | left | right
    pub position: String,
    /// 图标基准尺寸（32–96，默认 56，手册 §6.2）
    pub icon_size: u32,
    /// 自动隐藏：never | always | fullscreen
    pub auto_hide: String,
    /// 自动隐藏触发的边缘宽度（px，默认 2）
    pub auto_hide_edge: u32,
    /// 悬停延迟（ms，0–500）
    pub hover_delay: u32,
    /// 放大动画曲线：spring | ease | linear（T-M2-08）
    pub animation: String,
    /// Dock 项（持久化；为空时前端用内置默认项）
    pub items: Vec<crate::parts::dock::DockItem>,
}

impl Default for DockConfig {
    fn default() -> Self {
        Self {
            position: "bottom".into(),
            icon_size: 56,
            auto_hide: "never".into(),
            auto_hide_edge: 2,
            hover_delay: 0,
            animation: "spring".into(),
            items: Vec::new(),
        }
    }
}

impl DockConfig {
    /// 尺寸夹到手册允许的 32–96。
    pub fn clamped_icon_size(&self) -> u32 {
        self.icon_size.clamp(32, 96)
    }
}

/// 小组件布局（T-M3-11 持久化）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetsConfig {
    pub enabled: bool,
    /// 网格步长（px）
    pub grid: i32,
    /// 当前页（T-M3-12）
    pub page: u32,
    pub placements: Vec<crate::parts::widgets::WidgetPlacement>,
}

impl Default for WidgetsConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            grid: crate::parts::widgets::GRID,
            page: 0,
            placements: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub version: u32,
    /// M6：完整主题配置（原先只是一个字符串 preset 名）
    pub theme: crate::app::theme::ThemeConfig,
    pub dock: DockConfig,
    pub menubar: crate::parts::menubar::MenubarConfig,
    pub widgets: WidgetsConfig,
    pub island: crate::parts::island::IslandConfig,
    pub mission: crate::parts::mission::MissionConfig,
    pub hotkeys: crate::parts::mission::HotkeyConfig,
    pub context_menu: ContextMenuConfig,
    pub wallpaper: crate::wallpaper::WallpaperPersist,
    pub displays: crate::app::displays::DisplaysConfig,
    pub autostart: crate::app::autostart::AutoStartConfig,
    pub guard: crate::app::guard::GuardConfig,
    /// 首次运行向导是否已走完（T-M7-07）
    #[serde(default)]
    pub onboarded: bool,
    /// 便携模式：配置写在 exe 同目录的 `data/`（T-M7-01 绿色版）
    #[serde(default)]
    pub portable: bool,
}

/// T-M4-14：资源管理器右键菜单。只存「是否已注册」，卸载时据此清理。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ContextMenuConfig {
    pub enabled: bool,
    /// 上次注册时的可执行文件路径（绿色版换目录后要重装）
    pub registered_exe: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            theme: crate::app::theme::ThemeConfig::default(),
            dock: DockConfig::default(),
            menubar: crate::parts::menubar::MenubarConfig::default(),
            widgets: WidgetsConfig::default(),
            island: crate::parts::island::IslandConfig::default(),
            mission: crate::parts::mission::MissionConfig::default(),
            hotkeys: crate::parts::mission::HotkeyConfig::default(),
            context_menu: ContextMenuConfig::default(),
            wallpaper: crate::wallpaper::WallpaperPersist::default(),
            displays: crate::app::displays::DisplaysConfig::default(),
            autostart: crate::app::autostart::AutoStartConfig::default(),
            guard: crate::app::guard::GuardConfig::default(),
            onboarded: false,
            portable: false,
        }
    }
}

/// 全局 AppHandle：让不持有 `AppHandle` 的纯逻辑函数也能读写配置。
///
/// 只存一次；`setup` 阶段调用 [`install_handle`]。读配置的代码不该层层传 handle。
static APP: OnceLock<tauri::AppHandle> = OnceLock::new();

pub fn install_handle(app: &tauri::AppHandle) {
    let _ = APP.set(app.clone());
}

/// 不带 handle 的读；未安装 handle 时返回默认值（测试/预览环境）。
pub fn load_global() -> AppConfig {
    match APP.get() {
        Some(app) => load(app),
        None => AppConfig::default(),
    }
}

/// 不带 handle 的写。
pub fn save_global(cfg: &AppConfig) -> Result<(), String> {
    match APP.get() {
        Some(app) => save(app, cfg).map_err(|e| format!("写入配置失败：{e}")),
        None => Err("配置尚未初始化".into()),
    }
}

/// exe 旁边放一个 `desop-portable.txt` 就切到便携模式：配置写在 `<exe目录>/data/`。
///
/// 用「标记文件」而不是命令行参数，是因为要能在**第一次读配置之前**就知道——
/// 而第一次读配置时 config.json 还不存在，没地方存这个选择。
pub fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if dir.join("desop-portable.txt").is_file() {
        Some(dir.join("data"))
    } else {
        None
    }
}

pub fn config_dir(app: &tauri::AppHandle) -> anyhow::Result<PathBuf> {
    if let Some(p) = portable_dir() {
        return Ok(p);
    }
    Ok(app.path().app_config_dir()?)
}

pub fn config_path(app: &tauri::AppHandle) -> anyhow::Result<PathBuf> {
    Ok(config_dir(app)?.join("config.json"))
}

/// 读取配置；文件不存在或解析失败时返回默认值（并记 WARN）。
pub fn load(app: &tauri::AppHandle) -> AppConfig {
    match config_path(app) {
        Ok(path) => load_from(&path),
        Err(e) => {
            tracing::warn!("配置目录不可用，使用默认配置：{e}");
            AppConfig::default()
        }
    }
}

pub fn load_from(path: &Path) -> AppConfig {
    match std::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<AppConfig>(&bytes) {
            Ok(cfg) => cfg,
            Err(e) => {
                tracing::warn!("配置解析失败（{}），使用默认配置：{e}", path.display());
                AppConfig::default()
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => AppConfig::default(),
        Err(e) => {
            tracing::warn!("配置读取失败（{}）：{e}", path.display());
            AppConfig::default()
        }
    }
}

/// 原子写入：先写 `<name>.tmp`，再 rename 覆盖。
pub fn write_config_atomic(path: &Path, cfg: &AppConfig) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    let data = serde_json::to_vec_pretty(cfg)?;
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(&data)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn save(app: &tauri::AppHandle, cfg: &AppConfig) -> anyhow::Result<()> {
    write_config_atomic(&config_path(app)?, cfg)
}

#[tauri::command]
pub fn cfg_get(app: tauri::AppHandle) -> Result<String, String> {
    let cfg = load(&app);
    serde_json::to_string(&cfg).map_err(|e| format!("序列化配置失败：{e}"))
}

#[tauri::command]
pub fn cfg_set(app: tauri::AppHandle, json: String) -> Result<(), String> {
    let cfg: AppConfig = serde_json::from_str(&json).map_err(|e| format!("配置 JSON 无效：{e}"))?;
    save(&app, &cfg).map_err(|e| format!("写入配置失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("desop-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn config_atomic_write_roundtrip() {
        let dir = tmp_dir("cfg");
        let path = dir.join("config.json");
        let cfg = AppConfig::default();
        write_config_atomic(&path, &cfg).unwrap();
        assert!(path.exists());
        assert!(
            !path.with_extension("json.tmp").exists(),
            "临时文件必须被 rename 掉"
        );
        let read: AppConfig = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(read, cfg);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_missing_file_yields_default() {
        let dir = tmp_dir("cfg-missing");
        let cfg = load_from(&dir.join("nope.json"));
        assert_eq!(cfg, AppConfig::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_corrupt_file_yields_default() {
        let dir = tmp_dir("cfg-corrupt");
        let path = dir.join("config.json");
        std::fs::write(&path, b"{ not json").unwrap();
        assert_eq!(load_from(&path), AppConfig::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
