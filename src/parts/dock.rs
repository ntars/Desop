//! Dock（T-M2-01..14）。
//!
//! 分层：
//! - **数据**：`DockItem` 持久化在配置里（`AppConfig.dock.items`）
//! - **纯逻辑**：布局度量、运行状态匹配、状态组装 —— 全部可单测，不碰 Win32
//! - **副作用**：启动程序、提取图标、查询运行进程 —— 走 `platform` trait
//!
//! 手册 §6.2 的度量关系：栏高 = 图标 + 16，间距 = 图标 × 0.18，圆角 = 图标 × 0.22。

use std::path::{Path, PathBuf};

use base64::Engine as _;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DockItemKind {
    App,
    Folder,
    Separator,
    Trash,
    /// 外部 shell 入口（如 `shell:AppsFolder`）。手册 §4.4 坑 1 要求：
    /// 隐藏任务栏后开始菜单打不开，Dock 必须有替代入口。
    Shell,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockItem {
    pub id: String,
    pub kind: DockItemKind,
    /// .lnk / .exe / 文件夹路径
    pub path: String,
    /// 显示名（空则用文件名）
    #[serde(default)]
    pub label: String,
    /// 自定义图标图片路径（T-M2-09）
    #[serde(default)]
    pub custom_icon: Option<String>,
    /// 启动参数（T-M2-05）
    #[serde(default)]
    pub args: Option<String>,
    /// 分组名（T-M2-13：同组折叠）
    #[serde(default)]
    pub group: Option<String>,
}

impl DockItem {
    fn new(id: &str, kind: DockItemKind, path: impl Into<String>, label: &str) -> Self {
        Self {
            id: id.into(),
            kind,
            path: path.into(),
            label: label.into(),
            custom_icon: None,
            args: None,
            group: None,
        }
    }

    /// 展示名：优先 label，其次文件名去扩展名。
    pub fn display_name(&self) -> String {
        if !self.label.trim().is_empty() {
            return self.label.clone();
        }
        stem_of(&self.path)
    }
}

/// 视图模型：持久化字段 + 运行时字段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockItemView {
    pub id: String,
    pub kind: DockItemKind,
    pub path: String,
    pub label: String,
    pub running: bool,
    pub minimized: usize,
    pub group: Option<String>,
    pub has_custom_icon: bool,
}

/// 分组渲染单元（T-M2-13）：相邻且 `group` 相同的项合并成一段。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockGroupView {
    /// `None` 表示独立项；`Some(name)` 表示可折叠的一组
    pub group: Option<String>,
    pub items: Vec<DockItemView>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockState {
    pub position: String,
    pub icon_size: u32,
    pub auto_hide: String,
    pub hover_delay: u32,
    pub visible: bool,
    /// 放大动画曲线：spring | ease | linear（T-M2-08）
    pub animation: String,
    pub items: Vec<DockItemView>,
    /// 分组后的渲染序列（T-M2-13）
    pub groups: Vec<DockGroupView>,
}

/// 布局度量（手册 §6.2）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DockMetrics {
    pub icon: u32,
    /// 栏高 = 图标 + 上下各 8px
    pub bar_height: u32,
    /// 图标间距 = 图标 × 0.18
    pub gap: u32,
    /// 圆角 = 图标 × 0.22
    pub radius: u32,
    /// 运行指示点直径
    pub dot: u32,
}

/// 计算布局度量；尺寸先夹到 32–96。
pub fn metrics(icon_size: u32) -> DockMetrics {
    let icon = icon_size.clamp(32, 96);
    DockMetrics {
        icon,
        bar_height: icon + 16,
        gap: ((icon as f64 * 0.18).round() as u32).max(1),
        radius: ((icon as f64 * 0.22).round() as u32).max(1),
        dot: 4,
    }
}

/// 路径规范化：小写 + 统一反斜杠（Windows 比较用）。
pub fn normalize_path(p: &str) -> String {
    p.trim().to_lowercase().replace('/', "\\")
}

/// 文件名去扩展名。
///
/// **不能用 `std::path`**：Windows 路径用 `\` 分隔，而 `std::path` 在非 Windows 上
/// 只认 `/`，会把 `C:\Windows\notepad.exe` 整串当成文件名——
/// 单测在 macOS 上跑，必须自己按两种分隔符切。
pub fn stem_of(p: &str) -> String {
    let s = p.trim();
    let name = s.rsplit(['\\', '/']).next().unwrap_or(s);
    match name.rfind('.') {
        Some(i) if i > 0 => name[..i].to_string(),
        _ => name.to_string(),
    }
}

/// 运行状态匹配（T-M2-06）。
///
/// 三级规则，任一命中即算运行：
/// 1. 规范化后的完整路径相等（.exe 直接命中）
/// 2. 文件名去扩展名相等（.lnk 指向的程序）
/// 3. 展示名与某进程名去扩展名相等（用户自定义 label 的场景）
pub fn matches_running(item: &DockItem, running: &[String]) -> bool {
    if running.is_empty() {
        return false;
    }
    // shell: 入口没有对应的可执行文件，永远不显示运行点。
    if matches!(item.kind, DockItemKind::Shell) {
        return false;
    }
    let target = normalize_path(&item.path);
    let target_stem = stem_of(&item.path).to_lowercase();
    let label = item.display_name().to_lowercase();

    running.iter().any(|exe| {
        let exe_norm = normalize_path(exe);
        if exe_norm == target {
            return true;
        }
        let exe_stem = stem_of(&exe_norm).to_lowercase();
        exe_stem == target_stem || exe_stem == label
    })
}

/// 放大动画曲线（T-M2-08）：名字 → CSS `transition-timing-function`。
///
/// - `spring`：Q 弹（Apple Dock 的手感，超调约 6%）
/// - `ease`：标准缓动（Cubic-bezier 的默认值）
/// - `linear`：匀速（性能最省，低端机可切）
pub fn animation_timing(name: &str) -> &'static str {
    match name {
        "linear" => "linear",
        "ease" => "cubic-bezier(0.25, 0.1, 0.25, 1)",
        _ => "cubic-bezier(0.34, 1.56, 0.64, 1)",
    }
}

/// 分组折叠（T-M2-13）：把相邻同组项合并，其它项各自成段。
pub fn group_runs(items: &[DockItemView]) -> Vec<DockGroupView> {
    let mut out: Vec<DockGroupView> = Vec::new();
    for it in items {
        let key = it.group.clone().filter(|g| !g.trim().is_empty());
        match (key, out.last_mut()) {
            (Some(name), Some(last)) if last.group.as_deref() == Some(name.as_str()) => {
                last.items.push(it.clone());
            }
            (k, _) => out.push(DockGroupView {
                group: k,
                items: vec![it.clone()],
            }),
        }
    }
    out
}

/// 某一项对应的最小化窗口数（T-M2-14 的运行点样式用）。
pub fn minimized_count(item: &DockItem, minimized: &[String]) -> usize {
    if minimized.is_empty() {
        return 0;
    }
    minimized
        .iter()
        .filter(|exe| matches_running(item, std::slice::from_ref(*exe)))
        .count()
}

/// 把配置项 + 运行进程表组装成前端可直接渲染的状态。
pub fn build_state(cfg: &crate::app::config::DockConfig, running: &[String]) -> DockState {
    build_state_with(cfg, running, &[])
}

/// 带最小化窗口信息的组装（T-M2-14）。
pub fn build_state_with(
    cfg: &crate::app::config::DockConfig,
    running: &[String],
    minimized: &[String],
) -> DockState {
    let items: Vec<DockItemView> = cfg
        .items
        .iter()
        .map(|it| DockItemView {
            id: it.id.clone(),
            kind: it.kind,
            path: it.path.clone(),
            label: it.display_name(),
            running: matches_running(it, running),
            minimized: minimized_count(it, minimized),
            group: it.group.clone(),
            has_custom_icon: it.custom_icon.is_some(),
        })
        .collect();

    let groups = group_runs(&items);
    DockState {
        position: cfg.position.clone(),
        icon_size: cfg.clamped_icon_size(),
        auto_hide: cfg.auto_hide.clone(),
        hover_delay: cfg.hover_delay,
        visible: true,
        animation: cfg.animation.clone(),
        items,
        groups,
    }
}

/// 首次运行的默认 Dock 项（Windows 自带 + 常见开发工具，路径不存在时前端降级显示）。
pub fn default_items() -> Vec<DockItem> {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into());
    let sys = format!(r"{windir}\System32");
    let mut v = vec![
        // 手册 §4.4 坑 1：隐藏任务栏后开始菜单入口消失了，这里必须补一个。
        // `shell:AppsFolder` 由 ShellExecuteW 打开「所有应用」列表。
        DockItem::new("start", DockItemKind::Shell, "shell:AppsFolder", "开始"),
        DockItem::new(
            "explorer",
            DockItemKind::Folder,
            format!(r"{windir}\explorer.exe"),
            "文件资源管理器",
        ),
        DockItem::new(
            "cmd",
            DockItemKind::App,
            format!(r"{sys}\cmd.exe"),
            "命令提示符",
        ),
        DockItem::new(
            "notepad",
            DockItemKind::App,
            format!(r"{sys}\notepad.exe"),
            "记事本",
        ),
        DockItem::new(
            "mspaint",
            DockItemKind::App,
            format!(r"{sys}\mspaint.exe"),
            "画图",
        ),
        DockItem::new(
            "calc",
            DockItemKind::App,
            format!(r"{sys}\calc.exe"),
            "计算器",
        ),
        DockItem::new(
            "taskmgr",
            DockItemKind::App,
            format!(r"{sys}\Taskmgr.exe"),
            "任务管理器",
        ),
        DockItem::new("settings", DockItemKind::App, "ms-settings:", "设置"),
        DockItem::new("separator-1", DockItemKind::Separator, String::new(), ""),
        DockItem::new(
            "trash",
            DockItemKind::Trash,
            "shell:RecycleBinFolder",
            "回收站",
        ),
    ];
    // 分组示例（T-M2-13）：把两个开发工具放进同一组
    if let Some(item) = v.iter_mut().find(|i| i.id == "cmd") {
        item.group = Some("开发".into());
    }
    if let Some(item) = v.iter_mut().find(|i| i.id == "notepad") {
        item.group = Some("开发".into());
    }
    v
}

/// 纯逻辑：按 id 顺序重排，未列出的按原顺序追加。
pub fn reorder_items(items: &[DockItem], ids: &[String]) -> Vec<DockItem> {
    let mut ordered: Vec<DockItem> = Vec::with_capacity(items.len());
    for id in ids {
        if let Some(it) = items.iter().find(|i| &i.id == id) {
            ordered.push(it.clone());
        }
    }
    for it in items {
        if !ids.iter().any(|id| id == &it.id) {
            ordered.push(it.clone());
        }
    }
    ordered
}

/// 图标缓存文件名：sha256(path + size) 前 16 位。
pub fn icon_cache_key(path: &str, size: u32) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(normalize_path(path).as_bytes());
    h.update(b"|");
    h.update(size.to_le_bytes());
    let digest = h.finalize();
    digest.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// 提取图标 → mac 化 → PNG → `data:image/png;base64,...`。
///
/// 失败一律降级为色块占位（R-DES-15），并记 WARN。
pub fn icon_data_url(path: &str, size: u32) -> String {
    // `shell:` 入口没有可执行文件，SHGetFileInfoW 必然失败；直接给确定性色块，
    // 避免每次刷新都刷一条 WARN。
    if path.starts_with("shell:") {
        return encode_png_data_url(&crate::parts::icon_mac::placeholder_icon(path));
    }
    let macified = match crate::platform::icon_source().extract_rgba(Path::new(path), 128) {
        Ok(img) => crate::parts::icon_mac::macify(img),
        Err(e) => {
            tracing::warn!("图标提取失败，降级为色块（{path}）：{e}");
            crate::parts::icon_mac::placeholder_icon(path)
        }
    };
    let _ = size;
    encode_png_data_url(&macified)
}

/// T-M2-09：优先用自定义图片，失败回退程序图标。
pub fn icon_data_url_for(path: &str, custom: Option<&str>, size: u32) -> String {
    if let Some(c) = custom {
        match image::open(c) {
            Ok(img) => return encode_png_data_url(&crate::parts::icon_mac::macify(img.to_rgba8())),
            Err(e) => tracing::warn!("自定义图标读取失败，回退程序图标（{c}）：{e}"),
        }
    }
    icon_data_url(path, size)
}

/// PNG → data URL（拆出来便于单测）。
pub fn encode_png_data_url(img: &image::RgbaImage) -> String {
    use image::ImageEncoder;
    let mut buf = Vec::new();
    let encoder = image::codecs::png::PngEncoder::new(&mut buf);
    if encoder
        .write_image(
            img.as_raw(),
            img.width(),
            img.height(),
            image::ExtendedColorType::Rgba8,
        )
        .is_err()
    {
        return String::new();
    }
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buf)
    )
}

/// 图标磁盘缓存路径：`<cache_dir>/icon-cache/<key>.png`。
pub fn icon_cache_path(cache_dir: &Path, path: &str, size: u32) -> PathBuf {
    cache_dir
        .join("icon-cache")
        .join(format!("{}.png", icon_cache_key(path, size)))
}

// ───────────────────────── 命令层 ─────────────────────────

fn dock_cfg(app: &tauri::AppHandle) -> crate::app::config::AppConfig {
    let mut cfg = crate::app::config::load(app);
    if cfg.dock.items.is_empty() {
        cfg.dock.items = default_items();
    }
    cfg
}

fn running_list() -> Vec<String> {
    match crate::platform::window_track().running_executables() {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("查询运行进程失败：{e}");
            Vec::new()
        }
    }
}

fn minimized_list() -> Vec<String> {
    match crate::platform::window_track().minimized_executables() {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("查询最小化窗口失败：{e}");
            Vec::new()
        }
    }
}

/// 当前 Dock 状态（位置、尺寸、各项运行指示）。
#[tauri::command]
pub fn part_dock_state(app: tauri::AppHandle) -> Result<String, String> {
    let cfg = dock_cfg(&app);
    let running = running_list();
    let minimized = minimized_list();
    let state = build_state_with(&cfg.dock, &running, &minimized);
    serde_json::to_string(&state).map_err(|e| format!("序列化 Dock 状态失败：{e}"))
}

/// T-M2-05：启动指定 Dock 项。
#[tauri::command]
pub fn part_dock_launch(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let cfg = dock_cfg(&app);
    let item = cfg
        .dock
        .items
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("Dock 项不存在：{id}"))?;
    crate::platform::launcher()
        .launch(
            Path::new(&item.path),
            item.args.as_deref(),
            Path::new(&item.path).parent(),
        )
        .map_err(|e| format!("启动失败：{e}"))
}

/// T-M2-11/12：更新 Dock 外观偏好（只改传入的字段）。
#[tauri::command]
pub fn part_dock_prefs(
    app: tauri::AppHandle,
    position: Option<String>,
    icon_size: Option<u32>,
    auto_hide: Option<String>,
    animation: Option<String>,
) -> Result<(), String> {
    let mut cfg = crate::app::config::load(&app);
    if cfg.dock.items.is_empty() {
        cfg.dock.items = default_items();
    }
    if let Some(p) = position {
        if !matches!(p.as_str(), "bottom" | "left" | "right") {
            return Err(format!("非法位置：{p}"));
        }
        cfg.dock.position = p;
    }
    if let Some(s) = icon_size {
        cfg.dock.icon_size = s.clamp(32, 96);
    }
    if let Some(a) = auto_hide {
        if !matches!(a.as_str(), "never" | "always" | "fullscreen") {
            return Err(format!("非法自动隐藏模式：{a}"));
        }
        cfg.dock.auto_hide = a;
    }
    if let Some(anim) = animation {
        if !matches!(anim.as_str(), "spring" | "ease" | "linear") {
            return Err(format!("非法动画曲线：{anim}"));
        }
        cfg.dock.animation = anim;
    }
    crate::app::config::save(&app, &cfg).map_err(|e| format!("写入配置失败：{e}"))
}

/// T-M2-10：按前端给出的 id 顺序重排 Dock 项；未列出的项保持原相对顺序追加在尾部。
#[tauri::command]
pub fn part_dock_reorder(app: tauri::AppHandle, ids: Vec<String>) -> Result<(), String> {
    let mut cfg = crate::app::config::load(&app);
    if cfg.dock.items.is_empty() {
        cfg.dock.items = default_items();
    }
    let mut ordered: Vec<DockItem> = Vec::with_capacity(cfg.dock.items.len());
    for id in &ids {
        if let Some(it) = cfg.dock.items.iter().find(|i| &i.id == id) {
            ordered.push(it.clone());
        }
    }
    for it in &cfg.dock.items {
        if !ids.iter().any(|id| id == &it.id) {
            ordered.push(it.clone());
        }
    }
    cfg.dock.items = ordered;
    crate::app::config::save(&app, &cfg).map_err(|e| format!("写入配置失败：{e}"))
}

/// T-M2-07：四态点击。返回 `not_running`（已启动）/ `foregrounded` / `minimized` / `restored`。
#[tauri::command]
pub fn part_dock_click(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let cfg = dock_cfg(&app);
    let item = cfg
        .dock
        .items
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("Dock 项不存在：{id}"))?;

    let outcome = crate::platform::window_activate()
        .toggle(&item.path)
        .map_err(|e| format!("切换窗口失败：{e}"))?;

    if outcome == "not_running" {
        crate::platform::launcher()
            .launch(
                std::path::Path::new(&item.path),
                item.args.as_deref(),
                std::path::Path::new(&item.path).parent(),
            )
            .map_err(|e| format!("启动失败：{e}"))?;
        return Ok("launched".into());
    }
    Ok(outcome)
}

/// T-M2-02：按需取某一项的图标（data URL）。
#[tauri::command]
pub fn part_dock_icon(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let cfg = dock_cfg(&app);
    let item = cfg
        .dock
        .items
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("Dock 项不存在：{id}"))?;
    Ok(icon_data_url_for(
        &item.path,
        item.custom_icon.as_deref(),
        cfg.dock.clamped_icon_size(),
    ))
}

/// T-M2-09：弹系统文件框选一张图片作为自定义图标。
#[tauri::command]
pub fn part_dock_set_icon(app: tauri::AppHandle, id: String) -> Result<String, String> {
    let mut cfg = crate::app::config::load(&app);
    if cfg.dock.items.is_empty() {
        cfg.dock.items = default_items();
    }
    let item = cfg
        .dock
        .items
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("Dock 项不存在：{id}"))?;

    let picked = crate::platform::file_dialog()
        .pick_image("选择图标图片")
        .map_err(|e| format!("打开文件选择框失败：{e}"))?;
    let Some(path) = picked else {
        return Ok("cancelled".into());
    };
    let shown = path.to_string_lossy().to_string();
    item.custom_icon = Some(shown.clone());
    crate::app::config::save(&app, &cfg).map_err(|e| format!("写入配置失败：{e}"))?;
    Ok(shown)
}

/// T-M2-09：清除自定义图标，恢复程序图标。
#[tauri::command]
pub fn part_dock_clear_icon(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let mut cfg = crate::app::config::load(&app);
    if cfg.dock.items.is_empty() {
        cfg.dock.items = default_items();
    }
    let item = cfg
        .dock
        .items
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("Dock 项不存在：{id}"))?;
    item.custom_icon = None;
    crate::app::config::save(&app, &cfg).map_err(|e| format!("写入配置失败：{e}"))
}

/// T-M2-14（降级方案）：把该程序的窗口隐藏到 Dock。
#[tauri::command]
pub fn part_dock_hide(app: tauri::AppHandle, id: String) -> Result<usize, String> {
    let cfg = dock_cfg(&app);
    let item = cfg
        .dock
        .items
        .iter()
        .find(|i| i.id == id)
        .ok_or_else(|| format!("Dock 项不存在：{id}"))?;
    crate::platform::window_activate()
        .hide(&item.path)
        .map_err(|e| format!("隐藏窗口失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, path: &str) -> DockItem {
        DockItem::new(id, DockItemKind::App, path, "")
    }

    #[test]
    fn metrics_follow_manual_ratios() {
        let m = metrics(56);
        assert_eq!(m.icon, 56);
        assert_eq!(m.bar_height, 72, "栏高 = 图标 + 16");
        assert_eq!(m.gap, 10, "间距 = 56 × 0.18 ≈ 10");
        assert_eq!(m.radius, 12, "圆角 = 56 × 0.22 ≈ 12");
        assert_eq!(m.dot, 4);
    }

    #[test]
    fn metrics_clamp_out_of_range_sizes() {
        assert_eq!(metrics(10).icon, 32);
        assert_eq!(metrics(500).icon, 96);
    }

    #[test]
    fn normalize_unifies_separators_and_case() {
        assert_eq!(
            normalize_path("C:/Windows/System32/NOTEPAD.EXE"),
            r"c:\windows\system32\notepad.exe"
        );
    }

    #[test]
    fn stem_strips_directory_and_extension() {
        assert_eq!(stem_of(r"C:\Windows\notepad.exe"), "notepad");
        assert_eq!(stem_of("ms-settings:"), "ms-settings:");
    }

    #[test]
    fn running_matches_full_path() {
        let it = item("a", r"C:\Windows\System32\notepad.exe");
        assert!(matches_running(
            &it,
            &[r"c:\windows\system32\notepad.exe".to_string()]
        ));
        assert!(!matches_running(
            &it,
            &[r"c:\windows\system32\mspaint.exe".to_string()]
        ));
    }

    #[test]
    fn running_matches_lnk_by_stem() {
        let it = item("a", r"C:\Users\me\Desktop\微信.lnk");
        assert!(matches_running(
            &it,
            &[r"d:\program files\wechat\微信.exe".to_string()]
        ));
    }

    #[test]
    fn running_empty_table_never_matches() {
        assert!(!matches_running(&item("a", "x.exe"), &[]));
    }

    #[test]
    fn build_state_marks_running_and_labels() {
        let cfg = crate::app::config::DockConfig {
            items: vec![
                item("n", r"C:\Windows\notepad.exe"),
                item("p", r"C:\Windows\mspaint.exe"),
            ],
            ..Default::default()
        };
        let st = build_state(&cfg, &[r"c:\windows\notepad.exe".to_string()]);
        assert_eq!(st.items.len(), 2);
        assert!(st.items[0].running);
        assert!(!st.items[1].running);
        assert_eq!(st.items[0].label, "notepad");
        assert_eq!(st.icon_size, 56);
        assert_eq!(st.position, "bottom");
    }

    #[test]
    fn default_items_lead_with_start_entry() {
        // 手册 §4.4 坑 1：隐藏任务栏后必须有开始菜单替代入口。
        let items = default_items();
        let first = items.first().expect("默认项不能为空");
        assert_eq!(first.id, "start");
        assert_eq!(first.kind, DockItemKind::Shell);
        assert!(first.path.starts_with("shell:"));
        assert!(!matches_running(
            first,
            &[r"c:\windows\explorer.exe".into()]
        ));
    }

    #[test]
    fn default_items_have_separator_and_trash() {
        let items = default_items();
        assert!(items.iter().any(|i| i.kind == DockItemKind::Separator));
        assert!(items.iter().any(|i| i.kind == DockItemKind::Trash));
        assert!(items.iter().filter(|i| i.group.is_some()).count() >= 2);
    }

    #[test]
    fn display_name_prefers_label_then_stem() {
        let mut it = item("a", r"C:\Windows\notepad.exe");
        assert_eq!(it.display_name(), "notepad");
        it.label = "记事本".into();
        assert_eq!(it.display_name(), "记事本");
    }

    #[test]
    fn cache_key_is_stable_and_path_case_insensitive() {
        let a = icon_cache_key(r"C:\Windows\notepad.exe", 56);
        let b = icon_cache_key(r"c:/windows/NOTEPAD.EXE", 56);
        let c = icon_cache_key(r"C:\Windows\notepad.exe", 96);
        assert_eq!(a.len(), 16);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn reorder_follows_given_ids_and_appends_rest() {
        let items = vec![
            item("a", r"C:\a.exe"),
            item("b", r"C:\b.exe"),
            item("c", r"C:\c.exe"),
        ];
        let out = reorder_items(&items, &["c".to_string(), "a".to_string()]);
        let ids: Vec<&str> = out.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["c", "a", "b"], "未列出的项按原顺序追加");
    }

    #[test]
    fn png_data_url_has_png_signature() {
        let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([1, 2, 3, 255]));
        let url = encode_png_data_url(&img);
        assert!(url.starts_with("data:image/png;base64,"));
        let b64 = url.trim_start_matches("data:image/png;base64,");
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(b64)
            .unwrap();
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn animation_timing_has_three_curves() {
        assert!(animation_timing("spring").contains("1.56"));
        assert_eq!(animation_timing("linear"), "linear");
        assert!(animation_timing("ease").starts_with("cubic-bezier"));
        // 未知值回落到弹性曲线，前端不会拿到空串
        assert_eq!(animation_timing("nope"), animation_timing("spring"));
    }

    fn view(id: &str, group: Option<&str>) -> DockItemView {
        DockItemView {
            id: id.into(),
            kind: DockItemKind::App,
            path: format!(r"c:\bin\{id}.exe"),
            label: id.into(),
            running: false,
            minimized: 0,
            group: group.map(|g| g.into()),
            has_custom_icon: false,
        }
    }

    #[test]
    fn group_runs_merges_adjacent_same_group() {
        let items = vec![
            view("a", Some("开发")),
            view("b", Some("开发")),
            view("c", None),
            view("d", Some("开发")),
        ];
        let runs = group_runs(&items);
        assert_eq!(runs.len(), 3, "两个不相邻的同名分组不能合并");
        assert_eq!(runs[0].group.as_deref(), Some("开发"));
        assert_eq!(runs[0].items.len(), 2);
        assert_eq!(runs[1].group, None);
        assert_eq!(runs[2].items.len(), 1);
    }

    #[test]
    fn group_runs_treats_blank_group_as_ungrouped() {
        let items = vec![view("a", Some("  ")), view("b", Some("  "))];
        let runs = group_runs(&items);
        assert_eq!(runs.len(), 2, "空白分组名不应折叠");
        assert!(runs.iter().all(|r| r.group.is_none()));
    }

    #[test]
    fn minimized_count_counts_per_item() {
        let mut it = item("notepad", r"c:\windows\system32\notepad.exe");
        it.label = String::new();
        let minimized = vec![
            r"c:\windows\system32\notepad.exe".to_string(),
            r"c:\windows\system32\notepad.exe".to_string(),
            r"c:\windows\system32\mspaint.exe".to_string(),
        ];
        assert_eq!(minimized_count(&it, &minimized), 2);
        assert_eq!(minimized_count(&it, &[]), 0);
    }

    #[test]
    fn custom_icon_falls_back_to_program_icon_on_bad_path() {
        // 自定义图标路径无效时不能 panic，必须回退（stub 平台下回退到色块）
        let url = icon_data_url_for(r"c:\windows\notepad.exe", Some("/no/such/icon.png"), 56);
        assert!(url.starts_with("data:image/png;base64,"));
    }
}
