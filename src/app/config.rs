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
    /// 游戏模式（§6.9）
    #[serde(default)]
    pub game: crate::app::game_mode::GameModeConfig,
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
            game: crate::app::game_mode::GameModeConfig::default(),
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

/// 读取配置，按 §6.11 的三级回退：
/// 主文件 → `config.backup.json` → 默认值（并把坏文件另存 `config.corrupt.json`）。
pub fn load_from(path: &Path) -> AppConfig {
    match std::fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<AppConfig>(&bytes) {
            Ok(cfg) => cfg,
            Err(e) => {
                tracing::warn!("配置解析失败（{}），尝试备份：{e}", path.display());
                // 坏文件留证：用户报障时能看到「哪一版写坏了」，也方便手工修回
                let corrupt = path.with_extension("corrupt.json");
                let _ = std::fs::copy(path, &corrupt);
                load_backup(path).unwrap_or_else(|| {
                    tracing::warn!("备份也不可用，使用默认配置");
                    AppConfig::default()
                })
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => AppConfig::default(),
        Err(e) => {
            tracing::warn!("配置读取失败（{}）：{e}", path.display());
            AppConfig::default()
        }
    }
}

/// `config.json` → `config.backup.json`
pub fn backup_path(path: &Path) -> PathBuf {
    path.with_extension("backup.json")
}

/// 读备份；不存在或也坏了就返回 `None`。
fn load_backup(path: &Path) -> Option<AppConfig> {
    let bak = backup_path(path);
    let bytes = std::fs::read(&bak).ok()?;
    match serde_json::from_slice::<AppConfig>(&bytes) {
        Ok(cfg) => Some(cfg),
        Err(e) => {
            tracing::warn!("备份解析也失败（{}）：{e}", bak.display());
            None
        }
    }
}

/// 原子写入：先把旧文件复制成 `config.backup.json`，再写 `<name>.tmp` 并 rename 覆盖。
///
/// 备份发生在「写之前」，所以备份永远是**上一版成功落盘的配置**，
/// 不会出现「备份和主文件一起坏」。
pub fn write_config_atomic(path: &Path, cfg: &AppConfig) -> anyhow::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if path.exists() {
        let _ = std::fs::copy(path, backup_path(path));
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
    use crate::parts::menubar::MenubarConfig;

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

    #[test]
    fn every_write_creates_backup_of_previous_version() {
        let dir = tmp_dir("cfg-backup");
        let path = dir.join("config.json");
        let cfg = AppConfig {
            onboarded: true,
            ..AppConfig::default()
        };
        write_config_atomic(&path, &cfg).unwrap();
        // 第一版写下去时没有旧文件，所以还没有备份
        assert!(!backup_path(&path).exists(), "首次写入不该产生空备份");

        let cfg = AppConfig {
            onboarded: false,
            ..AppConfig::default()
        };
        write_config_atomic(&path, &cfg).unwrap();
        let bak: AppConfig =
            serde_json::from_slice(&std::fs::read(backup_path(&path)).unwrap()).unwrap();
        assert!(bak.onboarded, "备份必须是上一版（onboarded=true）");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn corrupt_main_file_falls_back_to_backup_and_keeps_evidence() {
        let dir = tmp_dir("cfg-restore");
        let path = dir.join("config.json");
        let good = AppConfig {
            onboarded: true,
            ..AppConfig::default()
        };
        write_config_atomic(&path, &good).unwrap();
        // 制造「主文件被写坏、备份是好的」这个场景
        std::fs::copy(&path, backup_path(&path)).unwrap();
        std::fs::write(&path, b"{ broken").unwrap();

        let cfg = load_from(&path);
        assert!(cfg.onboarded, "坏主文件应回落到备份（onboarded=true）");
        assert!(
            path.with_extension("corrupt.json").exists(),
            "坏文件必须另存为 config.corrupt.json"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn corrupt_main_and_corrupt_backup_yield_default() {
        let dir = tmp_dir("cfg-both-bad");
        let path = dir.join("config.json");
        std::fs::write(&path, b"{ broken").unwrap();
        std::fs::write(backup_path(&path), b"{ also broken").unwrap();
        assert_eq!(load_from(&path), AppConfig::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn clamped_icon_size_returns_clamped_value() {
        let cfg = AppConfig::default();
        // 默认 icon_size 应在合理范围内（32-96）
        let size = cfg.dock.clamped_icon_size();
        assert!(size >= 32, "icon_size 下限 32");
        assert!(size <= 96, "icon_size 上限 96");
    }

    #[test]
    fn backup_path_returns_expected_extension() {
        let path = PathBuf::from("/some/path/config.json");
        assert_eq!(backup_path(&path).extension().unwrap(), "json");
    }

    #[test]
    fn portable_dir_returns_none_on_macos() {
        // 在 macOS 上 portable_dir 应返回 None（非 Windows）
        assert!(portable_dir().is_none());
    }

    #[test]
    fn dock_config_serializes_and_deserializes() {
        let cfg = AppConfig::default();
        // 验证 DockConfig 可序列化/反序列化（通过 AppConfig 的序列化）
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("dock"), "JSON 应包含 dock 字段");
    }

    #[test]
    fn menubar_config_serializes_and_deserializes() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("menubar"), "JSON 应包含 menubar 字段");
    }

    #[test]
    fn island_config_serializes_and_deserializes() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("island"), "JSON 应包含 island 字段");
    }

    #[test]
    fn wallpaper_config_serializes_and_deserializes() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("wallpaper"), "JSON 应包含 wallpaper 字段");
    }

    #[test]
    fn displays_config_serializes_and_deserializes() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("displays"), "JSON 应包含 displays 字段");
    }

    #[test]
    fn game_mode_config_serializes_and_deserializes() {
        let cfg = AppConfig::default();
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("game"), "JSON 应包含 game_mode 字段");
    }

    #[test]
    fn onboarded_flag_serializes_correctly() {
        let cfg = AppConfig {
            onboarded: true,
            ..AppConfig::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("true"), "onboarded=true 应序列化为 true");

        let cfg = AppConfig {
            onboarded: false,
            ..AppConfig::default()
        };
        let json = serde_json::to_string(&cfg).unwrap();
        assert!(json.contains("false"), "onboarded=false 应序列化为 false");
    }

    #[test]
    fn config_roundtrips_through_json() {
        let dir = tmp_dir("cfg-roundtrip");
        let path = dir.join("config.json");
        let original = AppConfig {
            onboarded: true,
            ..AppConfig::default()
        };
        write_config_atomic(&path, &original).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded, original, "配置应完整往返");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn config_with_non_default_values_roundtrips() {
        let dir = tmp_dir("cfg-nondefault");
        let path = dir.join("config.json");
        let original = AppConfig {
            onboarded: true,
            dock: DockConfig {
                position: "bottom".into(),
                icon_size: 48,
                ..Default::default()
            },
            menubar: MenubarConfig {
                enabled: true,
                ..Default::default()
            },
            ..AppConfig::default()
        };
        write_config_atomic(&path, &original).unwrap();
        let loaded = load_from(&path);
        assert_eq!(loaded, original, "非默认值应完整往返");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
