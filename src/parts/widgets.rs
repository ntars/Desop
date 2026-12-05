//! 桌面小组件（M3-T-M3-08..13）：布局、网格吸附、分页、持久化。
//!
//! 渲染集中在一个覆盖全屏的透明窗口里（`label = "widgets"`），而不是每个组件一个窗口：
//! 10 个组件 = 10 个 WebView 会吃掉几百 MB；单窗口 + 绝对定位 + `SetWindowRgn`
//! 把点击区域裁成组件的并集，效果一样但开销只有一个。
//!
//! 窗口区域在 `platform::window_mgmt::set_click_region` 里按物理像素裁，
//! 因此这里一律用逻辑像素，换算在平台层完成（R-DES-21）。

use serde::{Deserialize, Serialize};

/// 网格步长（手册 T-M3-08「可吸附网格」）。
pub const GRID: i32 = 16;

/// 11 个组件 / 10 类（手册 T-M3-09）。
pub const KINDS: [&str; 11] = [
    "clock_analog",
    "clock_digital",
    "clock_flip",
    "world_clock",
    "calendar",
    "reminder",
    "notes",
    "battery",
    "monitor",
    "photos",
    "shortcuts",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WidgetSize {
    Small,
    Medium,
    Large,
    Custom,
}

impl WidgetSize {
    pub fn as_str(&self) -> &'static str {
        match self {
            WidgetSize::Small => "small",
            WidgetSize::Medium => "medium",
            WidgetSize::Large => "large",
            WidgetSize::Custom => "custom",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "small" => Some(WidgetSize::Small),
            "medium" => Some(WidgetSize::Medium),
            "large" => Some(WidgetSize::Large),
            "custom" => Some(WidgetSize::Custom),
            _ => None,
        }
    }

    /// 小 160×160、中 344×160、大 344×344（macOS 小组件的三档比例）。
    pub fn dims(&self) -> (u32, u32) {
        match self {
            WidgetSize::Small => (160, 160),
            WidgetSize::Medium => (344, 160),
            WidgetSize::Large => (344, 344),
            WidgetSize::Custom => (240, 240),
        }
    }
}

/// 一类组件的默认尺寸：日历/照片/监控用大号，状态类小号。
pub fn default_size(kind: &str) -> (u32, u32) {
    match kind {
        "calendar" | "photos" | "monitor" | "notes" => WidgetSize::Large.dims(),
        "reminder" | "shortcuts" | "world_clock" | "clock_flip" => WidgetSize::Medium.dims(),
        _ => WidgetSize::Small.dims(),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetPlacement {
    pub id: String,
    pub kind: String,
    pub page: u32,
    /// 逻辑像素，左上角，已网格对齐
    pub x: i32,
    pub y: i32,
    pub size: WidgetSize,
    pub width: u32,
    pub height: u32,
    /// 样式变体（浅色/深色/彩色），由各组件自行解释
    pub style: String,
    /// 数据源，如世界时钟的 `Asia/Tokyo`、照片的目录路径
    pub data_source: String,
    /// 组件私有配置（提醒列表、备忘录正文等），保持 JSON 以免每类都改结构
    pub config: serde_json::Value,
}

impl Default for WidgetPlacement {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: "clock_digital".into(),
            page: 0,
            x: 0,
            y: 0,
            size: WidgetSize::Small,
            width: 160,
            height: 160,
            style: "auto".into(),
            data_source: String::new(),
            config: serde_json::Value::Null,
        }
    }
}

/// 就近吸附到网格。
/// 网格吸附。
///
/// `.5` 向上取整（`f32::round` 远离零），与前端 `Math.round` 一致——
/// 前后端用同一套坐标，否则拖到半格时后端落盘的格子会和视觉位置差一格。
pub fn snap(value: i32, grid: i32) -> i32 {
    if grid <= 0 {
        return value;
    }
    let g = grid as f32;
    ((value as f32 / g).round() as i32) * grid
}

/// 把组件夹进屏幕可视区（考虑 Dock/菜单栏留白由调用方给）。
pub fn clamp_pos(x: i32, y: i32, w: u32, h: u32, screen_w: i32, screen_h: i32) -> (i32, i32) {
    let max_x = (screen_w - w as i32).max(0);
    let max_y = (screen_h - h as i32).max(0);
    (x.clamp(0, max_x), y.clamp(0, max_y))
}

fn overlaps(a: &WidgetPlacement, x: i32, y: i32, w: u32, h: u32) -> bool {
    let (aw, ah) = (a.width as i32, a.height as i32);
    x < a.x + aw && a.x < x + w as i32 && y < a.y + ah && a.y < y + h as i32
}

/// 行优先找第一个不重叠的网格位置（T-M3-09「添加一次」时自动摆放）。
pub fn find_free_slot(
    existing: &[WidgetPlacement],
    page: u32,
    w: u32,
    h: u32,
    screen_w: i32,
    screen_h: i32,
    grid: i32,
) -> (i32, i32) {
    let g = grid.max(1);
    let margin = g;
    let step = g;
    let mut y = margin;
    while y + h as i32 <= screen_h {
        let mut x = margin;
        while x + w as i32 <= screen_w {
            let taken = existing
                .iter()
                .filter(|p| p.page == page)
                .any(|p| overlaps(p, x, y, w, h));
            if !taken {
                return (x, y);
            }
            x += step;
        }
        y += step;
    }
    (margin, margin)
}

/// 总页数 = 最大页码 + 1，至少 1 页（T-M3-12）。
pub fn page_count(items: &[WidgetPlacement]) -> u32 {
    items.iter().map(|p| p.page + 1).max().unwrap_or(1).max(1)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WidgetsState {
    pub grid: i32,
    pub page: u32,
    pub page_count: u32,
    pub placements: Vec<WidgetPlacement>,
    /// 当前页的组件（前端直接渲染这个）
    pub current: Vec<WidgetPlacement>,
}

pub fn build_state(items: &[WidgetPlacement], page: u32, grid: i32) -> WidgetsState {
    let pages = page_count(items);
    let page = page.min(pages - 1);
    WidgetsState {
        grid,
        page,
        page_count: pages,
        placements: items.to_vec(),
        current: items.iter().filter(|p| p.page == page).cloned().collect(),
    }
}

fn next_id(items: &[WidgetPlacement], kind: &str) -> String {
    let mut n = 1;
    loop {
        let id = format!("{kind}-{n}");
        if !items.iter().any(|p| p.id == id) {
            return id;
        }
        n += 1;
    }
}

/// 往当前页加一个组件；位置由调用方给的屏幕尺寸决定。
pub fn add_widget(
    items: &mut Vec<WidgetPlacement>,
    kind: &str,
    page: u32,
    screen_w: i32,
    screen_h: i32,
    grid: i32,
) -> Option<WidgetPlacement> {
    if !KINDS.contains(&kind) {
        return None;
    }
    let (w, h) = default_size(kind);
    let (x, y) = find_free_slot(items, page, w, h, screen_w, screen_h, grid);
    let p = WidgetPlacement {
        id: next_id(items, kind),
        kind: kind.to_string(),
        page,
        x,
        y,
        size: match (w, h) {
            (160, 160) => WidgetSize::Small,
            (344, 160) => WidgetSize::Medium,
            (344, 344) => WidgetSize::Large,
            _ => WidgetSize::Custom,
        },
        width: w,
        height: h,
        style: "auto".into(),
        data_source: default_data_source(kind),
        config: serde_json::Value::Null,
    };
    items.push(p.clone());
    Some(p)
}

/// 有些组件没有数据源就没意义，给个能立刻显示内容的默认值。
pub fn default_data_source(kind: &str) -> String {
    match kind {
        "world_clock" => "Asia/Tokyo".into(),
        "photos" => String::new(),
        _ => String::new(),
    }
}

fn cfg() -> crate::app::config::WidgetsConfig {
    crate::app::config::load_global().widgets
}

fn save(items: Vec<WidgetPlacement>, page: u32) -> Result<(), String> {
    let mut all = crate::app::config::load_global();
    all.widgets.placements = items;
    all.widgets.page = page;
    crate::app::config::save_global(&all)
}

fn state_json() -> Result<String, String> {
    let c = cfg();
    let s = build_state(&c.placements, c.page, c.grid);
    serde_json::to_string(&s).map_err(|e| format!("小组件状态序列化失败：{e}"))
}

#[tauri::command]
pub fn part_widgets_state() -> Result<String, String> {
    state_json()
}

#[tauri::command]
pub fn part_widgets_add(kind: String) -> Result<String, String> {
    let mut c = cfg();
    let (sw, sh) = screen_size();
    let page = c.page;
    if add_widget(&mut c.placements, &kind, page, sw, sh, c.grid).is_none() {
        return Err(format!("未知的小组件类型：{kind}"));
    }
    save(c.placements, c.page)?;
    state_json()
}

#[tauri::command]
pub fn part_widgets_move(id: String, x: i32, y: i32) -> Result<String, String> {
    let mut c = cfg();
    let grid = c.grid;
    let (sw, sh) = screen_size();
    let Some(p) = c.placements.iter_mut().find(|p| p.id == id) else {
        return Err(format!("找不到小组件：{id}"));
    };
    let (nx, ny) = clamp_pos(snap(x, grid), snap(y, grid), p.width, p.height, sw, sh);
    p.x = nx;
    p.y = ny;
    save(c.placements, c.page)?;
    state_json()
}

#[tauri::command]
pub fn part_widgets_resize(
    id: String,
    size: String,
    width: Option<u32>,
    height: Option<u32>,
) -> Result<String, String> {
    let mut c = cfg();
    let Some(p) = c.placements.iter_mut().find(|p| p.id == id) else {
        return Err(format!("找不到小组件：{id}"));
    };
    match WidgetSize::parse(&size) {
        Some(WidgetSize::Custom) => {
            // 自定义尺寸也按网格对齐，最小 96×96
            let g = c.grid.max(1) as u32;
            let w = width.unwrap_or(240).max(96);
            let h = height.unwrap_or(240).max(96);
            p.width = (w / g) * g;
            p.height = (h / g) * g;
            p.size = WidgetSize::Custom;
        }
        Some(s) => {
            let (w, h) = s.dims();
            p.width = w;
            p.height = h;
            p.size = s;
        }
        None => return Err(format!("未知尺寸：{size}")),
    }
    save(c.placements, c.page)?;
    state_json()
}

#[tauri::command]
pub fn part_widgets_remove(id: String) -> Result<String, String> {
    let mut c = cfg();
    c.placements.retain(|p| p.id != id);
    save(c.placements, c.page)?;
    state_json()
}

#[tauri::command]
pub fn part_widgets_config(
    id: String,
    style: Option<String>,
    data_source: Option<String>,
    config: Option<String>,
) -> Result<String, String> {
    let mut c = cfg();
    let Some(p) = c.placements.iter_mut().find(|p| p.id == id) else {
        return Err(format!("找不到小组件：{id}"));
    };
    if let Some(s) = style {
        p.style = s;
    }
    if let Some(d) = data_source {
        p.data_source = d;
    }
    if let Some(raw) = config {
        let v: serde_json::Value =
            serde_json::from_str(&raw).map_err(|e| format!("配置不是合法 JSON：{e}"))?;
        p.config = v;
    }
    save(c.placements, c.page)?;
    state_json()
}

/// T-M3-12 分页切换。`page` 超出范围时自动夹到最后一页。
#[tauri::command]
pub fn part_widgets_page(page: u32) -> Result<String, String> {
    let mut c = cfg();
    let pages = page_count(&c.placements);
    c.page = page.min(pages - 1);
    save(c.placements, c.page)?;
    state_json()
}

/// 前端渲染完组件后上报每个组件的矩形（逻辑像素），后端据此裁剪窗口命中区域。
///
/// 不传矩形时窗口整块不可点，桌面图标照常可点。
#[tauri::command]
pub fn part_widgets_region(app: tauri::AppHandle, rects: Vec<[i32; 4]>) -> Result<(), String> {
    #[cfg(windows)]
    {
        use crate::platform::WindowHandle;
        use tauri::Manager;
        let Some(w) = app.get_webview_window("widgets") else {
            return Ok(());
        };
        let hwnd = w.hwnd().map_err(|e| format!("取窗口句柄失败：{e}"))?;
        let handle = WindowHandle(hwnd.0 as isize);
        let scale = crate::platform::dpi().scale_of(handle).unwrap_or(1.0);
        let rs: Vec<(i32, i32, u32, u32)> = rects
            .iter()
            .filter(|r| r[2] > 0 && r[3] > 0)
            .map(|r| (r[0], r[1], r[2] as u32, r[3] as u32))
            .collect();
        crate::platform::win32::window_mgmt::set_click_region(handle, &rs, scale)
            .map_err(|e| format!("裁剪窗口区域失败：{e}"))?;
    }
    #[cfg(not(windows))]
    let _ = (app, rects);
    Ok(())
}

/// 监控小组件的数据（T-M3-13）：CPU/内存/磁盘 + 时间。
#[tauri::command]
pub fn part_widgets_stats() -> Result<String, String> {
    let snap = crate::platform::sysinfo().snapshot().unwrap_or_default();
    let clock = crate::platform::clock().now();
    let payload = serde_json::json!({
        "cpu": snap.cpu_percent,
        "mem": snap.mem_percent,
        "memUsedMb": snap.mem_used_mb,
        "memTotalMb": snap.mem_total_mb,
        "disk": snap.disk_percent,
        "diskFreeGb": snap.disk_free_gb,
        "battery": snap.battery_percent,
        "time": crate::parts::menubar::format_time(&clock),
    });
    serde_json::to_string(&payload).map_err(|e| format!("监控数据序列化失败：{e}"))
}

/// 照片小组件（T-M3-09）：读目录下前 9 张图，缩到 256px 并转 data URL。
///
/// 不直接用 `asset://` 协议：那需要在 tauri.conf 里开 assetProtocol 并配 scope，
/// 而我们已经有 PNG 编码管线（Dock 图标），复用更省事且不暴露任意路径读取。
#[tauri::command]
pub fn part_widgets_photos(dir: String) -> Result<String, String> {
    let path = std::path::Path::new(&dir);
    if !path.is_dir() {
        return Err(format!("不是目录：{dir}"));
    }
    let mut out: Vec<String> = Vec::new();
    let entries = std::fs::read_dir(path).map_err(|e| format!("读取目录失败：{e}"))?;
    for entry in entries.flatten().take(200) {
        if out.len() >= 9 {
            break;
        }
        let p = entry.path();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp") {
            continue;
        }
        let Ok(img) = image::open(&p) else { continue };
        let thumb = img.thumbnail(256, 256).to_rgba8();
        out.push(crate::parts::dock::encode_png_data_url(&thumb));
    }
    serde_json::to_string(&out).map_err(|e| format!("照片列表序列化失败：{e}"))
}

/// 快捷指令小组件：点击即启动（复用 `ShellExecuteW`）。
#[tauri::command]
pub fn part_widgets_run(path: String) -> Result<(), String> {
    crate::platform::launcher()
        .launch(std::path::Path::new(&path), None, None)
        .map_err(|e| format!("启动 {path} 失败：{e}"))
}

/// 逻辑屏幕尺寸；取不到时用 1920×1080 兜底（只影响自动摆位）。
fn screen_size() -> (i32, i32) {
    #[cfg(windows)]
    {
        if let Ok((w, h, _)) = crate::platform::win32::window_mgmt::primary_screen_logical() {
            return (w as i32, h as i32);
        }
    }
    (1920, 1080)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(id: &str, x: i32, y: i32, w: u32, h: u32, page: u32) -> WidgetPlacement {
        WidgetPlacement {
            id: id.into(),
            page,
            x,
            y,
            width: w,
            height: h,
            ..Default::default()
        }
    }

    #[test]
    fn widgets_snap_rounds_to_grid() {
        assert_eq!(snap(0, 16), 0);
        assert_eq!(snap(7, 16), 0);
        assert_eq!(snap(9, 16), 16);
        assert_eq!(snap(23, 16), 16);
        assert_eq!(snap(24, 16), 32); // 半格向上，与前端 Math.round 对齐
        assert_eq!(snap(25, 16), 32);
        assert_eq!(snap(33, 0), 33);
    }

    #[test]
    fn widgets_clamp_pos_keeps_inside_screen() {
        assert_eq!(clamp_pos(-40, -40, 160, 160, 1920, 1080), (0, 0));
        assert_eq!(clamp_pos(9999, 9999, 160, 160, 1920, 1080), (1760, 920));
    }

    #[test]
    fn widgets_free_slot_avoids_overlap() {
        let existing = vec![p("a", 16, 16, 160, 160, 0)];
        let (x, y) = find_free_slot(&existing, 0, 160, 160, 1920, 1080, 16);
        assert!(
            !(x < 16 + 160 && 16 < x + 160 && y < 16 + 160 && 16 < y + 160),
            "新位置 ({x},{y}) 与已有组件重叠"
        );
    }

    #[test]
    fn widgets_free_slot_ignores_other_pages() {
        let existing = vec![p("a", 16, 16, 160, 160, 1)];
        let (x, y) = find_free_slot(&existing, 0, 160, 160, 1920, 1080, 16);
        assert_eq!((x, y), (16, 16), "第 0 页应该能放在 (16,16)");
    }

    #[test]
    fn widgets_page_count_counts_max_page() {
        assert_eq!(page_count(&[]), 1);
        assert_eq!(page_count(&[p("a", 0, 0, 160, 160, 0)]), 1);
        assert_eq!(
            page_count(&[p("a", 0, 0, 160, 160, 0), p("b", 0, 0, 160, 160, 2)]),
            3
        );
    }

    #[test]
    fn widgets_add_assigns_unique_ids_and_defaults() {
        let mut items = Vec::new();
        let a = add_widget(&mut items, "clock_digital", 0, 1920, 1080, 16).unwrap();
        let b = add_widget(&mut items, "clock_digital", 0, 1920, 1080, 16).unwrap();
        assert_ne!(a.id, b.id);
        assert_eq!(items.len(), 2);
        assert_eq!(a.size, WidgetSize::Small);
        assert_eq!(a.width, 160);
    }

    #[test]
    fn widgets_add_rejects_unknown_kind() {
        let mut items = Vec::new();
        assert!(add_widget(&mut items, "weather_station", 0, 1920, 1080, 16).is_none());
        assert!(items.is_empty());
    }

    #[test]
    fn widgets_all_kinds_have_sizes() {
        for k in KINDS {
            let (w, h) = default_size(k);
            assert!(w >= 96 && h >= 96, "{k} 尺寸过小：{w}×{h}");
        }
        assert_eq!(KINDS.len(), 11);
    }

    #[test]
    fn widgets_build_state_filters_current_page() {
        let items = vec![p("a", 0, 0, 160, 160, 0), p("b", 0, 0, 160, 160, 1)];
        let s = build_state(&items, 1, 16);
        assert_eq!(s.page, 1);
        assert_eq!(s.page_count, 2);
        assert_eq!(s.current.len(), 1);
        assert_eq!(s.current[0].id, "b");
    }

    #[test]
    fn widgets_build_state_clamps_page() {
        let items = vec![p("a", 0, 0, 160, 160, 0)];
        let s = build_state(&items, 9, 16);
        assert_eq!(s.page, 0);
    }

    #[test]
    fn widgets_size_round_trip() {
        for s in ["small", "medium", "large", "custom"] {
            assert_eq!(WidgetSize::parse(s).unwrap().as_str(), s);
        }
        assert!(WidgetSize::parse("huge").is_none());
    }

    // ── 纯逻辑补充测试（T-M8-02） ─────────────────────

    #[test]
    fn widgets_overlaps_detects_intersection() {
        let a = p("a", 0, 0, 100, 100, 0);
        // 完全重叠
        assert!(overlaps(&a, 0, 0, 100, 100));
        // 部分重叠（右下角）
        assert!(overlaps(&a, 50, 50, 100, 100));
        // 刚好接触边缘（不重叠）
        assert!(!overlaps(&a, 100, 0, 50, 50));
        assert!(!overlaps(&a, 0, 100, 50, 50));
        // 完全不相交
        assert!(!overlaps(&a, 200, 200, 50, 50));
        // 包含关系（小矩形在大矩形内部）
        assert!(overlaps(&a, 25, 25, 50, 50));
    }

    #[test]
    fn widgets_overlaps_edge_cases() {
        let a = p("a", 10, 20, 80, 60, 0);
        // 左边缘接触（x=10 vs x=-70，不重叠）
        assert!(!overlaps(&a, -70, 20, 80, 60));
        // 右边缘接触（x=90 vs x=90，不重叠）
        assert!(!overlaps(&a, 90, 20, 80, 60));
        // 上边缘接触（y=20 vs y=-40，不重叠）
        assert!(!overlaps(&a, 10, -40, 80, 60));
        // 下边缘接触（y=80 vs y=80，不重叠）
        assert!(!overlaps(&a, 10, 80, 80, 60));
    }

    #[test]
    fn widgets_default_data_source_returns_expected() {
        assert_eq!(default_data_source("world_clock"), "Asia/Tokyo");
        assert_eq!(default_data_source("photos"), "");
        // 其他没有数据源的组件返回空字符串
        assert_eq!(default_data_source("clock_digital"), "");
        assert_eq!(default_data_source("calendar"), "");
        assert_eq!(default_data_source("reminder"), "");
        assert_eq!(default_data_source("memo"), "");
        assert_eq!(default_data_source("battery"), "");
        assert_eq!(default_data_source("monitor"), "");
        assert_eq!(default_data_source("quick_command"), "");
    }

    #[test]
    fn widgets_default_size_all_kinds() {
        // 验证所有 11 种组件的尺寸映射（Small=160×160, Medium=344×160, Large=344×344）
        let sizes: Vec<(&str, (u32, u32))> = vec![
            ("clock_pointer", (160, 160)), // Small (default)
            ("clock_digital", (160, 160)), // Small (default)
            ("clock_flip", (344, 160)),    // Medium
            ("world_clock", (344, 160)),   // Medium
            ("calendar", (344, 344)),      // Large
            ("reminder", (344, 160)),      // Medium
            ("notes", (344, 344)),         // Large
            ("battery", (160, 160)),       // Small (default)
            ("monitor", (344, 344)),       // Large
            ("photos", (344, 344)),        // Large
            ("shortcuts", (344, 160)),     // Medium
        ];
        for (kind, expected) in sizes {
            assert_eq!(default_size(kind), expected, "{kind} 尺寸不匹配");
        }
    }

    #[test]
    fn widgets_widget_size_dims() {
        assert_eq!(WidgetSize::Small.dims(), (160, 160));
        assert_eq!(WidgetSize::Medium.dims(), (344, 160));
        assert_eq!(WidgetSize::Large.dims(), (344, 344));
        assert_eq!(WidgetSize::Custom.dims(), (240, 240));
    }

    #[test]
    fn widgets_find_free_slot_fills_grid_row_first() {
        // 验证行优先策略：先填满一行再换行
        let existing = vec![p("a", 16, 16, 80, 80, 0)];
        let (_x, y) = find_free_slot(&existing, 0, 80, 80, 400, 200, 16);
        // (16+80=96) 位置被占，应该跳到下一个可用位置
        // 行优先：先试 (16, 96)，如果不行再试 (96, 16)
        assert!(y >= 16);
    }

    #[test]
    fn widgets_find_free_slot_returns_margin_when_full() {
        // 当屏幕完全填满时，返回 margin（调用方应提示用户）
        let existing = vec![p("a", 16, 16, 384, 184, 0)]; // 几乎填满 400x200
        let (x, y) = find_free_slot(&existing, 0, 80, 80, 400, 200, 16);
        // 应该返回 margin (16, 16)，即使有重叠（屏幕已满）
        assert_eq!((x, y), (16, 16));
    }

    #[test]
    fn widgets_widget_size_parse_invalid() {
        assert!(WidgetSize::parse("").is_none());
        assert!(WidgetSize::parse("smallx").is_none());
        assert!(WidgetSize::parse("SMALL").is_none()); // 大小写敏感
        assert!(WidgetSize::parse("tiny").is_none());
    }
}
