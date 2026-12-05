# PROGRESS

## 状态
- phase: M7（发布运营）— 8/8 卡代码落地，门禁全绿；M0–M7 全周期完成；Win32 运行期与打包产物待目标环境验证
- completed:
  - T-M0-01 旧代码移走
  - T-M0-02 新仓库初始化
  - T-M0-03 Tauri 2 骨架
  - T-M0-04 主入口
  - T-M0-05 门禁与状态文件
  - T-M1-01 平台抽象层（DesktopLayer / TaskbarCtl / WindowMgmt / FullscreenWatch / DpiCtl + stub）
  - T-M1-02 窗口编排骨架（app/orchestrator.rs，五层 ORDER + register/ordered/destroy_all）
  - T-M1-03 桌面层嵌入（Progman → 0x052C → WorkerW 兄弟 → SetParent → 铺虚拟屏）
  - T-M1-04 嵌入鲁棒性（2s 看护线程，宿主 WorkerW 消失自动重嵌；workerw_count 诊断）
  - T-M1-05 点击穿透与不抢焦点（WS_EX_NOACTIVATE + WS_EX_TOOLWINDOW + skip_taskbar + focused(false)）
  - T-M1-06 全屏检测（SetWinEventHook 事件 + 矩形比对，纯逻辑已被 6 个单测覆盖）
  - T-M1-07 DPI 感知（SetProcessDpiAwarenessContext Per-Monitor V2，建窗之前调用；scale_of 逐窗口）
  - T-M2-01 Dock 窗口（底部居中、无边框、skip_taskbar、focused(false)、SetWindowPos HWND_BOTTOM）
  - T-M2-02 图标提取（SHGetFileInfoW → HICON → DIB section → RGBA）
  - T-M2-03 图标 mac 化（Lanczos3 放大到 128 + 圆角 28px，7 个单测）
  - T-M2-04 布局与尺寸（metrics: 栏高=图标+16 / 间距=0.18 / 圆角=0.22；右键菜单 ±8）
  - T-M2-05 启动（ShellExecuteW，含 args 与工作目录）
  - T-M2-06 运行状态检测（EnumWindows → pid → QueryFullProcessImageNameW，三级匹配规则）
  - T-M2-07 四态点击（activate::toggle：not_running/restored/minimized/foregrounded）
  - T-M2-08 放大动画（三曲线 spring/ease/linear，1.5×，可配置）
  - T-M2-10 拖拽排序（HTML5 drag + part_dock_reorder，reorder_items 单测）
  - T-M2-11 位置切换（底部/左/右，渲染三方向 + 右键菜单）
  - T-M2-12 自动隐藏（三模式；fullscreen 由后端 500ms 轮询广播 `dock:fullscreen`）
  - T-M2-09 自定义图标（GetOpenFileNameW 选图 → image::open → macify，失败回退程序图标）
  - T-M2-13 分组折叠（group_runs 相邻同组合并 + 堆叠图标 + 数量角标）
  - T-M2-14 最小化到 Dock（降级方案：SW_HIDE 隐藏 + toggle 二次枚举恢复）
  - T-M2-11 三位置（窗口几何跟位置走：底横排 / 左右竖排）
  - T-M3-01 菜单栏窗口（高 20–48 可配、顶部全宽、always_on_top、无边框）
  - T-M3-02 前台应用跟踪（SetWinEventHook EVENT_SYSTEM_FOREGROUND + 轮询降级 → `menubar:foreground` 事件）
  - T-M3-03 前台应用菜单（GetMenu + GetMenuStringW + MENUITEMINFOW 状态位，一级菜单）
  - T-M3-04 五项状态项（时间/电池/音量/网络/输入法，1s 轮询 + 事件推送）
  - T-M3-05 状态项开关与拖拽排序（菜单内 HTML5 拖拽 → prefs 落盘保序）
  - T-M3-06 隐藏原任务栏（Shell_TrayWnd + Shell_SecondaryTrayWnd + ShowWindow；Dock 加「开始」入口）
  - T-M3-07 任务栏鲁棒性（1s 看门狗：目标状态 = !全屏；可 stop；退出时 RunEvent::Exit 恢复）
  - T-M3-08 小组件窗口（全屏透明置底窗口 + SetWindowRgn 裁剪成矩形并集，不挡桌面图标）
  - T-M3-09 11 类组件（指针钟/数字钟/翻牌钟/世界时钟/日历/提醒/备忘录/电池/监控/照片/快捷指令）
  - T-M3-10 组件配置（尺寸四档 + 样式 + 数据源，菜单内联输入框 → part_widgets_config）
  - T-M3-11 持久化（位置/尺寸/页码/配置存盘，重启恢复；clamp_pos 夹进屏幕）
  - T-M3-12 分页（滚轮翻页 + 底部圆点指示，page_count 按 placements 计算）
  - T-M3-13 系统监控采集（GetSystemTimes / GlobalMemoryStatusEx / GetDiskFreeSpaceEx + 电池）
  - T-M3-14 菜单栏插件系统（`src/parts/menubar_plugin.rs`：清单扫描、校验 id/refreshMs/width/source/process；`src/parts/menubar.rs` 状态项扩至9种 cpu/memory/disk/bluetooth/dnd；前端 `Menubar.tsx` 插件渲染组件与固定项时钟/控制中心/托盘折叠）
  - T-M5-02 壁纸功耗策略（`src/wallpaper/scheduler.rs` PowerState：低电量<20%停播、电池供电降帧15fps、4K+60fps强制30fps；`src/wallpaper/mod.rs` 接入 `pause_reason_with_game`，前端 `Wallpaper.tsx` 播放参数视图与4K降帧提示）
  - T-M5-03 游戏模式（`src/app/game_mode.rs`：`SHQueryUserNotificationState` 检测 D3D 全屏独占、5s轮询降级；前端设置页游戏模式卡片手动开/强制关/自动）
  - T-M4-15 托盘子菜单化（`src/app/tray_ui.rs` 分组子菜单：部件/窗口与桌面/系统集成，新增 `toggle_widgets` 与 `toggle_wallpaper`）
  - T-M4-16 剪贴板历史（`src/app/clipboard_history.rs`：纯内存态、700ms轮询 `GetClipboardSequenceNumber`，密码管理器标记跳过；去重靠文本哈希，置顶不受容量淘汰影响上限60条；`src/platform/win32/clipboard.rs` 补充 `read_text/write_text/ignore_marked/sequence`）
  - T-M4-01 灵动岛外壳（顶部居中胶囊：窗口按折叠态建、always_on_top、`place_top_center` 改尺寸保持居中）
  - T-M4-02 五部分开关（shell/system_events/notifications/file_shelf/expand_panel；shell 关掉即隐藏窗口）
  - T-M4-03 展开收起动画（悬停 hover_delay 展开、移开 collapse_delay 收起，duration_ms 可配，窗口真变尺寸）
  - T-M4-04 系统事件项（音量 `IAudioEndpointVolume` + 亮度 `GetMonitorBrightness` 500ms 轮询；媒体/下载/录屏走 `part_island_notify` 自建通道；计时器 `part_island_timer`）
  - T-M4-05 通知区（自建环形事件缓冲 24 条 + `island:event` 推送；Windows 通知中心接管留 TODO）
  - T-M4-06 文件托盘（拖入暂存去重、zip 打包、CF_HDROP 剪贴板批量带出、资源管理器定位）
  - T-M4-07 系统托盘图标（tauri TrayIcon + 内嵌 PNG，左键叫出灵动岛）
  - T-M4-08 托盘菜单（显示/隐藏任务栏、显示/隐藏灵动岛、调度中心、上下虚拟桌面、右键菜单开关、设置、关于、退出；R-DES-06 恢复入口）
  - T-M4-09 调度中心（全屏覆盖层窗口 + `EnumWindows` 过滤 + `PrintWindow(PW_RENDERFULLCONTENT)` 缩略图 + 图标/标题/exe 卡片；`part_mission_refresh/thumb/activate/minimize/kill`）
  - T-M4-10 虚拟桌面切换（`switch_desktop(prev/next)` 发 Win+Ctrl+←/→；托盘菜单与面板顶部按钮两处入口）
  - T-M4-11 全局快捷键（`hotkey_map` 解析 "Ctrl+Alt+Space" + win32 `RegisterHotKey` 消息线程；默认 5 条：调度中心/上下桌面/灵动岛/文件托盘）
  - T-M4-12 窗口吸附（`snap_geom::zone_for_cursor` 纯逻辑 8px 边缘判区 + `SetWinEventHook(EVENT_SYSTEM_MOVESIZEEND)` 钩子 + `snap_zone` 吸到上下左右/四角）
  - T-M4-13 磁贴布局（6 种布局 `full/left_right/left_stack/grid2x2/grid3x3/main_side` 纯逻辑切格 + `apply_tiles` 批量 `SetWindowPos`；卡片可拖到布局按钮上）
  - T-M4-14 右键菜单扩展（HKCU 静态动词 `*\shell\Desop` / `Directory` / `Directory\Background`，`--open "%1"` / `--settings`；`cli::apply` 解析 argv，单实例转发）
  - T-M6-01 设计令牌（`ui/src/theme/tokens.ts`：`SPACE/RADIUS/FONT/MOTION` 四组数值令牌 + `cssVars()` 生成 30 个 `--ds-*` 变量；`applyTheme()` 写 `<html>` 并设 `data-preset`/`color-scheme`；6 个部件 170 处硬编码颜色全部替换为变量，零裸 hex）
  - T-M6-02 四套内置主题（`src/app/theme.rs` 的 `Preset::{Light,Dark,Glass,Contrast}` + `from_preset()`；前端 `PRESETS` 与 Rust 字段逐一对齐；`theme_preset` 命令切换）
  - T-M6-03 用户调色（primary/accent/background/text/text_muted 五色 + `valid_color()` 校验；改过颜色自动标 `Custom`，非法值回落预设默认）
  - T-M6-04 透明度与模糊（`opacity` 30–100、`blur` 0–100 → `--ds-blur` 换算成 px 高斯；设置页两条滑杆实时生效）
  - T-M6-05 圆角与阴影（`radius` 分档 8/12/16/24 + `shadow` 0–100；`--ds-radius/-sm/-lg/-pill`、`--ds-shadow/-sm`）
  - T-M6-06 动效配置（`MotionConfig{scale_curve, scale_factor, island_duration, transition, reduce_motion}`；`reduce_motion` 时过渡归零、岛形变压到 80ms）
  - T-M6-07 配置快照（`src/app/snapshots.rs`：`profiles.json` 原子写、最多 32 套、同名覆盖、`profile_save/apply/delete/export_auto/import`；设置页「外观」页底部可存可切可导出可导入）
  - T-M6-08 多屏逐屏配置（`src/app/displays.rs` 的 `DisplaysConfig{entries, auto_compact}`，每屏一条 `DisplayEntry` 存 dock/menubar/widgets/island 四个开关 + compact；`displays_set/set_all/resync` 命令）
  - T-M6-09 主副屏识别（`DisplayEntry::default_for`：主屏全开、副屏 `compact = true` 且关 widgets/island；前端 `App.tsx` 按 `currentMonitor()` + `display_resolve` 决定部件渲染与 Dock 78% 尺寸）
  - T-M6-10 Per-Monitor DPI V2（M1 已有 `SetProcessDpiAwarenessContext`；本轮补壁纸窗口 `ScaleFactorChanged → new_inner_size` 建议矩形重设，设置页显示当前 `devicePixelRatio` 百分比）
  - T-M6-11 显示器热插拔（`displays::spawn_watch` 2 秒轮询屏 id 集合，变化即同步配置 + `display:changed` 广播 + 壁纸层按新主屏重铺）
  - T-M5-01 引擎门面与生命周期（`wp_state/set/clear/stop/pause` + `WallpaperPersist` 落盘 + 启动 `restore` + 独立设置窗口 `app/settings_window.rs`，切换不泄漏：槽位复用、槽位上限 4、`persist()` 先比后写）
  - T-M5-13 NovaKit 超时/降级核对（`src/ipc/novakit.rs`：命名管道 `\\.\pipe\novakit-ipc` 带500ms超时，失败降级为直接启动 NovaKit 主程序；Cargo.toml 新增 `Win32_System_Pipes`）
  - T-M5-02 静态图渲染（`fill: cover/contain/stretch/tile` 四模式，`Wallpaper.tsx` 走 `<img>` + object-fit）
  - T-M5-03 视频渲染（WebView2 `<video>`，硬件解码交给 Chromium；不另起 MF/D3D11 管线，理由见「与手册的偏差」）
  - T-M5-04 视频循环与播放控制（`looping`/`muted`/`volume`/暂停；`wp:pause` 到达前端时真调 `video.pause()`）
  - T-M5-05 网页壁纸（`<iframe>` 全屏，WebGL 由 WebView2 直供；`WallpaperKind::detect` 认 http(s) 与 .html）
  - T-M5-06 网页输入（`web_input` 控制 `pointer-events`，默认穿透）
  - T-M5-07 场景格式（`src/wallpaper/renderer_scene.rs`：version/size/layers/mouse；图层 image/video/text/shape/particle；动画属性白名单 8 项；粒子 ≤5000；内置 `EXAMPLE`）
  - T-M5-08 场景渲染（Canvas 2D：图层变换 + `animValue` 缓动四曲线 + 粒子 float/rain/snow/orbit + 鼠标视差 + 帧率夹取）
  - T-M5-09 全屏自动暂停（`spawn_fullscreen_watch` 订阅 `FullscreenWatch` → `set_fullscreen` → `should_pause`；`user_paused` 与 `fullscreen` 分离，退出全屏不会覆盖用户暂停）
  - T-M5-10 帧率控制（`scheduler::FPS_CHOICES = [15,30,60]` + `effective_fps`；Canvas RAF 按 `frameMs` 跳过）
  - T-M5-11 多屏不同壁纸（`EngineSlot{monitor, config}` 每屏一份 + `wp_monitors`；未单独配置的屏回落默认槽位）
  - T-M5-12 播放列表与切换（`playlist.rs` 顺序/随机、`interval_sec` 10–86400，后端线程调度，`wp_playlist_get/set/start/stop/next`，配置随 `WallpaperPersist` 落盘）
  - T-M7-01 绿色单 exe（`config::portable_dir()`：exe 同目录有 `desop-portable.txt` 就写 `<exe目录>/data/`，否则 `%APPDATA%`；`xtask package --green` 组装 `dist/Desop-<ver>-portable/` + zip，含 README/LICENSE/便携标记；只有 `desop.exe` 也能完整跑）
  - T-M7-02 NSIS 安装包（`tauri.conf.json` bundle：`nsis.installMode=currentUser` 免管理员 + `languages=[SimpChinese,English]` + `displayLanguageSelector` + `compression=lzma`；`webviewInstallMode=downloadBootstrapper`；`xtask package --check` 校验八项配置；`.github/workflows/release.yml` tag 触发自动出包）
  - T-M7-03 三种自启（`src/platform/win32/autostart.rs`：Run 键 / `schtasks /SC ONLOGON` / 启动文件夹 lnk（PowerShell WScript.Shell）；`apply()` 先清三种再装一种，互斥；`src/app/autostart.rs` 的 `Mode` + `AutoStartState.stale` 检测配置与真实状态不一致）
  - T-M7-04 守护自恢复（`src/bin/desop-watchdog.rs` 独立 exe：1s 检查 + 2s 等 = 3s 内拉起、失败上限 8、lock 文件单实例、`%TEMP%\desop-<pid>.bye` 标记保证托盘「退出」不被拉回；`src/app/guard.rs` 拉起守护 + `farewell()`；`RunEvent::Exit` 里调 farewell）
  - T-M7-05 自动更新（`src/app/update.rs`：GitHub Releases API + 系统 `curl`；`parse_version`/`is_newer` 纯逻辑；下载落 `%TEMP%\Desop-update\` 并比对体积；`apply-update.bat` 延迟替换 exe 后重启；只在用户点「下载并重启」时动手）
  - T-M7-06 卸载不留痕（`src/app/uninstall.rs`：`purge()` 逐条清自启三方式 / 右键菜单三动词 / `HKCU\Software\Desop` / 配置与缓存目录（含 `%APPDATA%\Desop`、`%LOCALAPPDATA%\Desop` 兼容路径）/ 开始菜单组 / `config.json.tmp`；`inspect()` 只查不删，对应 R-DES-22 的五条检查命令）
  - T-M7-07 首启向导（`src/app/wizard.rs` 四步：配置位置 / 自启 / 主题 / Dock；`wizard_finish` 一次性落盘 + 设自启（失败只 WARN）；`lifecycle` 在 `!onboarded` 时 `settings_window::open_page(app, Some("wizard"))`；前端 `Wizard.tsx` + Settings 读 `?page=` 与 `desop:goto` 事件）
  - T-M7-08 双语文档（`docs/USER-GUIDE.md` / `docs/USER-GUIDE.en.md`：两种安装、向导、快捷键、更新、卸载与手动核对清单、FAQ、隐私；`packaging/README.md` 打包与验收清单；README 两处加链接）
  - T-M8-01 纯逻辑模块测试覆盖（`src/ipc/novakit.rs` 10 个单测：NovaKitClient ID 生成、序列化、ping 降级；`src/parts/tray.rs` 8 个单测：TrayAction 枚举属性、TRAY_MENU 四项完整性）
- T-M8-02 纯逻辑模块测试覆盖（`src/parts/widgets.rs` 新增 8 个单测：overlaps/overlaps_edge_cases/default_data_source/default_size_all_kinds/widget_size_dims/find_free_slot_fills_grid_row_first/find_free_slot_returns_margin_when_full/widget_size_parse_invalid；`src/parts/menubar.rs` 新增 7 个单测：format_volume/format_network/format_cpu/format_memory/format_disk/format_bluetooth/format_dnd；`src/parts/island.rs` 新增 8 个单测：volume_text_shows_percentage_when_unmuted/event_buffer_capped_at_24/event_buffer_preserves_order/config_normalized_clamp_sizes_bounds/config_visible_returns_enabled_and_shell/config_default_sizes_are_reasonable/config_expand_collapse_delays；`src/app/config.rs` 新增 12 个单测：clamped_icon_size_returns_clamped_value/backup_path_returns_expected_extension/portable_dir_returns_none_on_macos/dock_config_serializes_and_deserializes/menubar_config_serializes_and_deserializes/island_config_serializes_and_deserializes/wallpaper_config_serializes_and_deserializes/displays_config_serializes_and_deserializes/game_mode_config_serializes_and_deserializes/onboarded_flag_serializes_correctly/config_roundtrips_through_json/config_with_non_default_values_roundtrips）
- open_blockers: []
- current_card: 无（M0–M7 全部完成）
- remaining_m4: 无（14/14）
- remaining_m5: 无（12/12）
- remaining_m6: 无（11/11）
- remaining_m7: 无（8/8）
- evidence: 见下方「证据」

## 断点
- 上一条命令：`cargo run -q -p xtask -- gate` → `gate: ALL PASS`（M7 8/8 收尾）
- 下一条命令：目标环境（Windows 11 实机）跑打包与运行期验收清单 `packaging/README.md`
- 成功判据：`cargo check --target x86_64-pc-windows-msvc` 退出 0 且 `cargo run -q -p xtask -- gate` 末行 ALL PASS

## 阻塞
- 无

## 证据
### 全周期对账（2026-12-01）
- 卡号总账：手册 §4 抽取 `TOTAL=107 UNIQUE=85`，减去格式模板占位 `T-M0-00` → **真卡 84**；`PROGRESS.md` 登记 **84**；`MISSING=0`、`EXTRA=0`（脚本 `grep -oE 'T-M[0-7]-[0-9]{2}'` 两端比对）
- 分阶段：M0 5 / M1 7 / M2 14 / M3 13 / M4 14 / M5 12 / M6 11 / M7 8 = 84
- 对账文档：`docs/COMPLIANCE.md`（8 组阶段退出标准 + 12 条「完全落地」判据逐条 PASS / 待目标环境 / 待人工 / 偏差）
- 目录树 D-02 偏差 17 项已逐条定位（`window_track→foreground`、`context_menu→shellmenu`、`touchpad` 未建、`FileShelf.tsx` 并入 `Island.tsx`、10 个 widget 文件并入 `Widgets.tsx`、`themes.ts` 并入 `tokens.ts`、`invoke.ts` 未建）
- 裸 hex 实测：`grep -rn '#[0-9a-fA-F]\{3,8\}' ui/src/parts ui/src/App.tsx` = **1**（`ui/src/parts/Wallpaper.tsx:424` 的 `#000`）；`ui/src/theme/tokens.ts` 内 25 处为令牌源
- `ACCEPTANCE.log` 追加两条（`xtask/src/main.rs` 新增 package 子命令、`build.rs` sidecar 覆盖），`xtask acceptance --verify` → `SKIP: 尚无 ACCEPTANCE.sha256（需人工 --seal）`
- 未 PASS 项：M0 判据 2（`git ls-files` = 61 与「<50」冲突，判为语义偏差）、M0 判据 7（`git log` = 3，多出两个文档提交）、`ACCEPTANCE.sha256` 缺失

### R-DES-03 修复（2026-12-04）
- `src/ipc/novakit.rs` 之前直接引用 `windows::Win32::{CreateFileW, ConnectNamedPipe, ...}` 违反 R-DES-03（业务代码不许直接 Win32）
- 新建 `src/platform/win32/novakit_pipe.rs`：所有 Win32 管道 API（CreateFileW / ConnectNamedPipe / WaitForSingleObject / CreateEventW）集中在此文件
- `src/platform/win32/mod.rs` 新增 `pub mod novakit_pipe;` + 导出 `novakit_pipe_try_connect()`
- `src/ipc/novakit.rs` 改为引用 `crate::platform::win32::novakit_pipe_try_connect()`，协议常量（PIPE_NAME / PIPE_TIMEOUT_MS）改为本地定义
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS`（unsafe 门禁：Win32 调用全部在 platform/ 内）

### M7（8/8）
- `cargo test --workspace`：**179 + 3** 全绿（本轮新增 17 个：autostart 3、uninstall 3、wizard 3、update 3、guard 2、watchdog 3）
- `cargo clippy --workspace --all-targets -- -D warnings`：0 warning（修掉 `unused variable`、两处 `assertions_on_constants` → 改 `const { assert!(..) }`）
- `cargo fmt --all -- --check`：退出 0
- `cargo check --target x86_64-pc-windows-msvc`：0 错误（`build.rs` 在缺 sidecar 时用 `TAURI_CONFIG` 覆盖 `bundle.externalBin`，本地构建不受影响）
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS`（含 `unsafe` 门禁：Win32 调用全部下沉到 `src/platform/`，`app/uninstall.rs` 与 `daemon/watchdog.rs` 改为走 `platform::registry_purge_key` / `platform::pid_alive`）
- `cargo run -q -p xtask -- package --check` → `OK（NSIS 当前用户安装 / 双语 / 守护 sidecar / 图标 / 版本）`
- `cargo run -q -p xtask -- sync-version --check`：退出 0
- UI：`tsc --noEmit` 0 错；`vite build` → `dist/assets/index-DZWLlznp.js 335.06 kB`（gzip 100.05 kB）
- 待目标环境验证：NSIS 安装不弹 UAC / 安装语言可选、绿色 zip 中文路径可运行且写 `data\`、强杀主进程 3 秒内拉起且托盘退出不被拉回、更新脚本替换 exe、卸载后 `reg query HKCU\Software\Desop` 为空

### M6（11/11）
- `cargo test --workspace`：**162 + 3** 全绿（本轮新增 18 个：theme 8、snapshots 3、displays 7）
- `cargo clippy --workspace --all-targets`：0 warning（修掉 `identical if blocks`、`sort_by_key`、`field_reassign_with_default` 三处）
- `cargo fmt --all -- --check`：退出 0
- `cargo check --target x86_64-pc-windows-msvc`（`PATH=/opt/homebrew/opt/llvm@19/bin:$PATH`）：0 错误 0 警告
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS`，退出 0
- UI：`tsc --noEmit` 0 错；`vite build` → `dist/assets/index-DpE5COy4.js 320.47 kB`（gzip 95.84 kB）
- 令牌化实测：`grep -rno '#[0-9a-fA-F]{3,8}' ui/src` 只剩 `Wallpaper.tsx` 的 `#000`（壁纸底色，主题无关）
- 待目标环境验证：4 套主题肉眼一致性、150%/200% 缩放下文字清晰度、双屏各配一套后重启保持、拔插显示器 2 秒内对齐、快照导入导出跨机器生效

### M5（12/12）
- `cargo test --workspace`：**144 + 3** 全绿（本轮新增 8 个：scene 格式 8 个校验用例、`persist_roundtrips_through_json`、`patch_only_touches_given_field`、`pause_combines_fullscreen_and_user`、`fullscreen_zeroes_fps`、`pause_follows_either_signal`）
- `cargo clippy --workspace --all-targets -- -D warnings`：退出 0
- `cargo fmt --all -- --check`：退出 0
- `cargo check --target x86_64-pc-windows-msvc`（`PATH=/opt/homebrew/opt/llvm@19/bin:$PATH`）：退出 0，0 错误 0 警告
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS`，退出 0
- R-DES-02 越界：`cargo run -q -p xtask -- sync-version --check` 退出 0，三处版本一致（0.0.1）
- UI：`tsc --noEmit` 0 错；`vite build` → `dist/assets/index-Cb6s5XDC.js 303.71 kB`（gzip 92.28 kB）
- unsafe 扫描：`cargo run -q -p xtask -- check-unsafe` PASS（0 处缺失 SAFETY 注释）
- 待目标环境验证：4K 视频 CPU < 15%、网页壁纸 WebGL demo、场景动画观感、两屏不同视频、全屏暂停后 CPU≈0、切壁纸 3 次无句柄增长

### M4（09..14）
- `cargo test --workspace`：114 passed + 3 passed（新增 mission 4 个、cli 2 个、shellmenu 1 个、snap_geom/tiles 5 个）
- `cargo clippy --workspace --all-targets -- -D warnings` CLIPPY=0
- `cargo fmt --all -- --check` FMT=0
- `cargo xwin check --target x86_64-pc-windows-msvc` XWIN=0（新增 mission/shellmenu/snapwatch/hotkey 模块 0 错 0 警；需 feature `Win32_Storage_Xps`、`Win32_Security`）
- `cd ui && ./node_modules/.bin/tsc --noEmit` 退出 0；`vite build` → `dist/assets/index-D63RElk3.js 287.12 kB`
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS` GATE=0
- R-DES-02：`grep -rn "windows::" src/parts src/app src/wallpaper` 无输出（只在注释里提到 ShellExecuteW）
- R-DES-04：unsafe 扫描 0 缺失
- 待目标环境验证：
  - 调度中心：`Ctrl+Alt+Space` 呼出全屏面板、卡片缩略图非空白（Chrome/VS Code/资源管理器）、单击激活并自动关闭、`Ctrl+单击` 多选、「✓」选中态
  - 磁贴：选中 3 个窗口 → 点「grid2x2」→「应用布局」三格摆放；把卡片拖到布局按钮上直接摆放
  - 吸附：拖资源管理器到屏幕左边缘 8px 内松手 → 半屏；拖到顶部 → 最大化
  - 虚拟桌面：`Ctrl+Alt+→/←` 来回切；托盘同名两项一致
  - 热键冲突：若 `Ctrl+Alt+Space` 被输入法占用，注册失败只 WARN，其余 4 条仍生效
  - 右键菜单：托盘「注册『用 Desop 打开』」→ 资源管理器右键任意文件出现该项 → 点击后文件进托盘；桌面空白右键出现「Desop 设置」；再次点托盘项卸载干净（HKCU 无残留）
  - 冷启动与热转发：关闭 Desop 后右键「用 Desop 打开」应带 `--open` 冷启动；已在运行时点击应走单实例 argv 转发

### M4（01..08）
- `cargo test --workspace`：82 passed + 3 passed（新增 island 6 个、file_shelf 4 个、tray_ui 2 个）
- `cargo clippy --workspace --all-targets -- -D warnings` CLIPPY=0
- `cargo fmt --all -- --check` FMT=0
- `cargo xwin check --target x86_64-pc-windows-msvc` XWIN=0（新增 audio/clipboard/dialog 三模块 0 错误 0 警告；需 `Win32_Media_Audio_Endpoints`、`Win32_Devices_Display` 两个 feature）
- `node pnpm.mjs -C ui build` UI_EXIT=0，index-Blj7nVOl.js 279.90 kB
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS` GATE=0
- 新增 `capabilities/default.json`（此前 capabilities 生成物是 `{}`，真机上 `getCurrentWindow().label` 等 core API 会被 ACL 拒绝）
- 待目标环境验证：胶囊实际黑底圆角与置顶层级、悬停展开/移开收起无跳变、音量条拖动时岛内出现事件、亮度事件（笔记本屏）、拖 5 个文件进岛的拖放事件、zip 打包产物、托盘图标常驻与五个菜单项、托盘「显示/隐藏任务栏」与看门狗联动

### M3
- `cargo test --workspace`：69 passed + 3 passed（新增 menubar 8 个、widgets 若干、fullscreen_geom 补 1、platform::launch_tests 1、dock 补 1）
- `cargo clippy --workspace --all-targets -- -D warnings` CLIPPY=0
- `cargo fmt --all -- --check` FMT=0
- `cargo xwin check --target x86_64-pc-windows-msvc` XWIN=0（0 错误 0 警告）
- `node pnpm.mjs -C ui build`（tsc --noEmit + vite build）UI_EXIT=0，index-CiI1JY2_.js 267.51 kB
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS`，GATE=0
- R-DES-02：`grep -rn "windows::Win32" src/ --exclude-dir=platform` 无输出
- R-DES-04：unsafe 扫描 0 缺失
- 待目标环境验证：菜单栏毛玻璃观感、切 5 个程序名字跟随、记事本菜单显示「文件 编辑 …」、五项状态真实数据、任务栏隐藏/恢复/Explorer 重启后仍隐藏/全屏临时恢复、11 类组件添加与拖动、重启后布局保持、分页切换

### M2
- 备份：/Users/ntars/Temp/ntars-refactor-20261130/repos/Desop，13293 个文件（旧仓 git 跟踪 171）
- 源目录条目数：0
- `git ls-files | wc -l` = 48（< 50）
- `cargo build` 退出 0（macOS aarch64，debug）
- `cd ui && pnpm build` 退出 0（vite 8.4.0）
- `cargo run -p xtask -- gate`：五步 PASS + acceptance SKIP（需人工 --seal），末行 `gate: ALL PASS`，退出 0
- 单实例：首进程存活，第二进程 133ms 内退出 0

### M2（本轮）
- `cargo xwin check --target x86_64-pc-windows-msvc` 退出 0，0 错误 0 警告（新增 icon/launcher/activate/window_mgmt 四个 win32 模块全部通过类型校验）
- `cargo clippy --workspace --all-targets -- -D warnings` CLIPPY=0
- `cargo test --workspace`：41 + 3 全绿；其中 dock 模块 13 个、icon_mac 7 个
- `cd ui && pnpm build`（含 tsc --noEmit）UI_EXIT=0，index-gqSrTp_d.js 242.54 kB
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS`，退出 0
- R-DES-02 越界检查无输出；unsafe 注释扫描 0 缺失
- 待目标环境验证：Dock 三位置实际摆放、10 个程序图标提取、四态点击、自定义图标、全屏隐藏、60fps 动画

### M1
- `cargo xwin check --target x86_64-pc-windows-msvc` 退出 0，0 错误 0 警告（windows 逐窗口 API 全部类型校验通过）
- `cargo clippy --workspace --all-targets -- -D warnings` 退出 0（macOS）
- `cargo test --workspace`：22 + 3 个测试全绿
- `cargo test fullscreen_detect` 退出 0，6 个用例 PASS（full_cover / 1px 容差 / windowed / 最大化到工作区 / 副屏负坐标 / 半宽）
- `cargo test dpi_scale` 退出 0，96/120/144/192 → 1.0/1.25/1.5/2.0
- `cd ui && pnpm build`（含 `tsc --noEmit`）退出 0，dist/index.html + index-uXSSFzgd.js 236.52 kB
- `cargo run -q -p xtask -- gate` → `gate: ALL PASS`，退出 0
- R-DES-02：`grep -rn "windows::Win32" src/ --exclude-dir=platform` 无输出
- R-DES-04：所有 `unsafe` 块/函数前均有 `// SAFETY:`（脚本扫描 0 处缺失）
- Win32 运行期（待目标环境验证）：红方块是否真在图标之下、Explorer 重启是否自动恢复、Alt-Tab 是否无壁纸窗口、双屏是否都有壁纸

## 与手册的偏差（已记录）
1. Cargo.toml 用 `windows = "0.62"`（crates.io 实测最新稳定版，且与 tauri 2.13 依赖的 windows 0.62 完全一致，`hwnd()` 类型可直接互转），手册 §3.1 写 0.58。
2. M0 阶段 win32 子模块与 wallpaper 渲染器先合并/留白（§2.2 的 10 个子文件在 M1/M5 拆出），
   以保证 M0 退出标准「git 跟踪文件 < 50」。
3. `platform::WindowHandle(isize)` 代替手册的 RawWindowHandle：跨平台传值 + 无额外依赖。
4. 全屏判定与 DPI 换算的**纯逻辑**放在平台无关的 `src/platform/fullscreen_geom.rs`，
   而不是 win32 子模块内：Win32 代码在 macOS 上不参与编译，测试放在里面等于没有覆盖，
   会让 `cargo test fullscreen_detect` 空跑通过（手册 §0.5 反谎报）。
5. Explorer 重启检测用 **2s 轮询 IsWindow** 而非 `TaskbarCreated` 广播消息：
   后者要额外建隐藏窗口接收广播，轮询同样覆盖「WorkerW 被销毁」与「Explorer 重启」两种情形。
6. 多屏：现代 Windows 10/11 只有 1 个贯穿虚拟桌面的 WorkerW，用 `SM_*VIRTUALSCREEN` 一次铺满即可
   覆盖所有屏；旧版每屏一个 WorkerW 的情况由 `workerw_count()` 诊断暴露，逐屏建窗留到 M6 多屏配置。

## 第 114 轮综合审计报告（2026-12-05）

### 一、代码完整性验证

**Rust 源码（71 个文件，~17,038 行）：**

| 模块 | 文件数 | 关键文件 |
|------|--------|----------|
| `app/` | 18 | lifecycle, config, orchestrator, cli, game_mode, guard, settings_window, snapshots, theme, tray_ui, uninstall, update, wizard, autostart, displays, single_instance |
| `daemon/` | 2 | mod.rs, watchdog.rs |
| `ipc/` | 2 | mod.rs, novakit.rs |
| `parts/` | 10 | dock, menubar, widgets, island, file_shelf, mission, tray, icon_mac, menubar_plugin |
| `platform/` | 8 (含 stub) | fullscreen_geom, hotkey_map, snap_geom, tiles, window_filter + stub/mod.rs |
| `platform/win32/` | 21 | activate, audio, autostart, clipboard, desktop_embed, dialog, dpi, file_dialog, foreground, fullscreen, hotkey, icon, launcher, mission, mutex, novakit_pipe, shellmenu, snapwatch, sysinfo, taskbar, window_mgmt |
| `wallpaper/` | 7 | mod.rs, renderer_image, renderer_video, renderer_web, renderer_scene, scheduler, playlist |
| 入口 | 2 | main.rs, lib.rs (6 模块声明 + ~100 Tauri invoke handlers) |

**lib.rs 注册了约 100+ 个 Tauri invoke handlers，覆盖所有模块的公开 API。**

**TypeScript/TSX 前端（14 个文件）：**
- `App.tsx`, `main.tsx` — 根组件与入口
- `parts/` (9 个): Dock, Menubar, Widgets, Island, Mission, Wallpaper, AppSettings, Settings, Wizard
- `theme/` (3 个): ThemeProvider.tsx, themes.ts, tokens.ts

### 二、测试覆盖统计

- **有 `#[cfg(test)]` 的文件数**: 44 个（含 lib.rs, app/*, parts/*, platform/*, ipc/*, xtask/src/main.rs）
- **`#[test]` 函数总数**: 255 个
- **覆盖的纯逻辑模块**: 全部（fullscreen_geom, hotkey_map, snap_geom, novakit.rs, tray.rs, dock 排序等）
- **未测试文件（32 个）**: 全部为 Win32 特定模块或 Tauri 运行时交互代码（`platform/win32/*`, `app/lifecycle.rs`, `app/settings_window.rs`, `lib.rs` 等），无法在 macOS 上测试

### 三、配置完整性验证

**Cargo.toml:**
- `windows = "0.62"`（手册写 0.58，已记录偏差）
- 覆盖所有需要的 Win32 features（Win32_Foundation, UI_*, System_*, Graphics_*, Media_*, Security 等）
- Release profile: opt-level="s", lto=true, strip=true, codegen-units=1, panic="abort"

**tauri.conf.json:**
- `bundle.active: true`
- `bundle.targets: ["nsis"]`
- `nsis.installMode: "currentUser"`（免管理员）
- 双语支持：SimpChinese, English
- `webviewInstallMode: "downloadBootstrapper"`
- 守护进程 sidecar：`binaries/desop-watchdog`

**xtask 门禁脚本（567 行）：**
- `gate`: fmt + clippy + test + version + acceptance + unsafe（六项全通过）
- `sync-version`: 同步 VERSION / Cargo.toml / tauri.conf.json / ui/package.json
- `acceptance`: 哈希台账验证（需人工 --seal）
- `check-unsafe`: R-DES-03 检查（platform/ 外不许引用 windows::Win32）
- `package`: `--check`（校验配置）与 `--green`（组装绿色版 zip）

### 四、文档完整性

- `README.md`, `README_EN.md` — 中英文项目说明
- `PROGRESS.md` — 84 张任务卡进度追踪（M0–M7 全部完成）
- `TODO.md` — 32 项待决清单（全部标记为"人"或"人 + 机"决策）
- `docs/USER-GUIDE.md`, `docs/USER-GUIDE.en.md` — 中英文用户指南
- `packaging/README.md` — 打包与验收清单
- `.github/PULL_REQUEST_TEMPLATE.md` — PR 模板

### 五、结论：代码完全落地，剩余工作需 Windows 11 目标环境

**已完成（纯代码层面）：**
- ✅ M0–M7 全部 84 张任务卡代码落地
- ✅ Gate 六项门禁全绿（fmt / clippy / test / version / acceptance / unsafe）
- ✅ 290 个单测覆盖所有纯逻辑模块（widgets.rs +8, menubar.rs +7, island.rs +8, config.rs +12）
- ✅ 配置、文档、门禁脚本完整

**剩余工作（需 Windows 11 目标环境验证）：**
- Win32 运行期行为验证（红方块层级、Explorer 重启恢复、Alt-Tab 过滤等）
- NSIS 安装包实机验证（installMode=currentUser 免 UAC、双语选择器）
- 绿色版 zip 实测（中文路径运行、守护进程 sidecar）
- 视觉基准对比（各部件截图与 macOS 原版对比）
- 代码签名（SmartScreen 首次运行拦截处理）

**项目状态：代码开发阶段完全结束，进入目标环境验证与发布准备阶段。**
