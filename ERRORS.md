# 错误模式库

| 日期 | 规则 ID | 根因 | 正确做法 |
|---|---|---|---|
| 2026-11-30 | R-DES-04 | `BOOL` 在 windows 0.62 从 `Win32::Foundation` 移到了 `windows::core`，照 0.58 的老写法 import 会 E0432 | 从 `windows::core::{w, BOOL, PCWSTR}` 导入；handle 类 API 变动先 `grep "pub unsafe fn <名字>" ~/.cargo/registry/.../windows-0.62.2/src/Windows/**/*.rs` 看真实签名再动手 |
| 2026-11-30 | T-M1-03 | `IsWindow` / `SetParent` 的参数是 `Option<HWND>` 或返回值型 `Result<HWND>`：`SetParent` 的**旧父为 NULL 时返回 NULL**，windows-rs 把它当 Err，直接 `?` 会误判失败 | `let _ = SetParent(...)` 后用 `GetParent` 复核真实父窗口；`IsWindow(Some(hw))` |
| 2026-11-30 | T-M1-06 | 把纯逻辑（矩形比对、DPI 换算）写在 `#[cfg(windows)]` 模块内，测试在 macOS 上根本不编译，`cargo test fullscreen_detect` 以 0 用例「通过」——假绿 | 纯逻辑必须下沉到平台无关模块（`src/platform/fullscreen_geom.rs`），win32 侧只做取数据与调用 |
| 2026-11-30 | 通用 | `spawn_all(&self, app: &AppHandle)` 在非 Windows 分支用不到 `app`，`-D warnings` 直接拦死 | 分支里加 `#[cfg(not(windows))] let _ = app;` |
| 2026-11-30 | 工具链 | tauri 构建脚本找不到 `llvm-rc` 会 panic `NotAttempted("llvm-rc")`；`/opt/homebrew/opt/llvm` 这个前缀并不存在 | `export PATH="/opt/homebrew/opt/llvm@19/bin:$PATH"`（llvm@19）+ `export XWIN_ACCEPT_LICENSE=1` |
| 2026-11-30 | T-M2-06 | `stem_of` 用了 `std::path::Path::file_stem`：Windows 路径用 `\` 分隔，而 `std::path` 在 macOS 上只认 `/`，把 `C:\Windows\notepad.exe` 整串当文件名，4 个单测假失败 | 路径解析自己按 `['\\','/']` 切，不依赖 `std::path` 的平台语义 |
| 2026-11-30 | T-M2-05 | `use windows::Win32::Foundation::BOOL` 再次踩坑（0.62 已迁到 `windows::core`） | 见上一条；win32 模块统一从 `windows::core` 取 `BOOL` |
| 2026-11-30 | 通用 | `DockItem::new(id, kind, "ms-settings:".into(), ...)` 与 `impl Into<String>` 形参二次推断冲突 → E0283 | 调用处直接传 `&str`，不要提前 `.into()` |
| 2026-11-30 | 通用 | `let mut cfg = DockConfig::default(); cfg.items = ...` 触发 clippy `field_reassign_with_default`（-D warnings 直接失败） | 用结构体字面量 + `..Default::default()` |
| 2026-11-30 | T-M2-14 | 「钩子接管别人 WndProc 做最小化动画」需要全局 DLL 注入，稳定性不可接受 | 按手册许可的降级路径：`ShowWindow(SW_HIDE)` 隐藏 + `toggle` 第二遍枚举（含不可见窗口）恢复；完整方案入 TODO 等人工决策 |
| 2026-11-30 | T-M2-09 | 自定义图标最初走 `SHGetFileInfoW`，对 .png 返回的是「文件类型图标」而非图片本身 | 自定义图标改走 `image::open`（需 png/jpeg/ico feature），失败再回退程序图标 |
| 2026-11-30 | T-M2-11 | Dock 窗口位置原来固定算在屏幕底部，选「左侧」时窗口仍在底下（只是前端 transform 变了） | 窗口几何跟 `position` 走：底部横排、左右竖排，宽度/高度互换 |
| 2026-11-30 | T-M3-08 | 小组件网格吸附 `snap` 用 `f32::round`（.5 向远离零），与前端 `Math.round` 一致，但单测里按「.5 向下」写的期望 → 假失败 | 统一为半格向上，测试与注释都写明「与前端 Math.round 对齐」，否则拖到半格时落盘坐标与视觉差一格 |
| 2026-11-30 | 工具链 | 用工作区自带的 node（v24）跑 pnpm 构建 UI，`vite build` 报 `Cannot find module '@rolldown/binding-darwin-universal'`（node_modules 里只装了 `binding-darwin-arm64`） | 用系统 `/opt/homebrew/bin/node`（v26）执行 pnpm：`/opt/homebrew/bin/node <pnpm.mjs 路径> -C ui build`；tsc 阶段两边都能过，只有 rolldown 的原生绑定挑 node 主版本 |
| 2026-11-30 | T-M3-07 | 任务栏看门狗只管「被恢复就重新隐藏」，漏了手册要求的「全屏应用时临时恢复」；而且关掉隐藏配置后线程仍在跑 | 看门狗单轮按「目标状态 = !全屏」统一判据（`fullscreen_geom::taskbar_should_hide`），并加 `stop_watchdog()` + `WATCHDOG_STARTED` 复位，否则下次开启时以为线程还活着直接返回 |
| 2026-11-30 | T-M3-05 | 状态项菜单按 `KIND_ORDER` 固定顺序渲染，拖拽排序改的是数组但界面看不出来 | 菜单项直接渲染 `state.status_items`（后端 `normalize_status_items` 已保序并补齐缺失项） |
| 2026-11-30 | T-M3-06 | `ShellExecuteW` 前的前置检查只放行 `://`，`shell:AppsFolder` 被判「路径不存在」，隐藏任务栏后开始菜单入口失效 | 抽出纯逻辑 `platform::launch_precheck(path, exists)`，放行 `shell:` 前缀；Dock 默认项首位加「开始」（`DockItemKind::Shell`） |
| 2026-11-30 | T-M3-01 | `MenubarState` 追加 `hide_taskbar` 时按错字段锚点替换，结构体没加上而构造处加了 → E0560 | 改结构体字段时先 `grep -n "struct <名字>" -A 12` 看清真实字段顺序，再动构造处 |
| 2026-11-30 | T-M4-04 | `IAudioEndpointVolume` 不在 `Win32::Media::Audio` 根下，而在 `Win32::Media::Audio::Endpoints`，且后者被独立 feature 门控 | 加 `Win32_Media_Audio_Endpoints`；亮度走 `Win32_Devices_Display`（`GetMonitorBrightness` 返回 `i32` 不是 `Result`，别写 `.is_err()`）；`POINT` 在 `Win32::Foundation` 不在 `Graphics::Gdi` |
| 2026-11-30 | T-M4-06 | `DROPFILES` 的两个 `BOOL` 字段是 `windows::core::BOOL`，写 `windows::Foundation::BOOL` 要额外开 `Foundation` feature | 剪贴板/外壳相关结构体里的 BOOL 一律 `windows::core::BOOL`；`GlobalFree` 在 `Win32::Foundation` 不在 `System::Memory` |
| 2026-11-30 | 通用 | 事件缓冲 / 文件托盘是全局 `static`，多个 `#[test]` 并行跑时互相 `clear()`，出现「缓冲明明是 24 条却只剩 12」的假失败 | 测试模块加 `static TEST_LOCK: Mutex<()>` 串行化；共享全局状态的测试必须当成临界区 |
| 2026-11-30 | T-M4-01 | `part_island_resize` 写了两份（一次在早前实现、一次重复追加）→ E0428 连带三个宏名冲突 | 加命令前先 `grep -n "fn part_island_resize" src/parts/island.rs`，同名命令的 `#[tauri::command]` 会同时生成 `__cmd__` / `__tauri_command_name__` 两个符号 |
| 2026-11-30 | T-M4-01 | `part_island_prefs` 收 8 个 `Option` 参数，clippy `too_many_arguments` 直接 -D 失败 | 改成 `IslandPatch` 结构体参数（8 个同类型可选参数在调用处极易错位，这条 lint 有实际价值） |
| 2026-11-30 | T-M4-07 | 权限文件缺失：`gen/schemas/capabilities.json` 与构建产物都是 `{}`，真机上前端 core API（`getCurrentWindow().label`、事件监听）会被 ACL 拒绝，而编译期完全无感 | 建 `capabilities/default.json`（`windows: ["*"]` + `core:default`）；`core:window:allow-label` 这类权限名并不存在，写完必须让 tauri build script 校验一次（它会打印全部合法权限名） |
| 2026-11-30 | T-M4-09 | `PrintWindow` 不在 `Win32::Graphics::Gdi` 而在 `Win32::Storage::Xps`（独立 feature `Win32_Storage_Xps`），且第三参是 `PRINT_WINDOW_FLAGS` 结构体而非 u32 常量 | `PRINT_WINDOW_FLAGS(2)`（= PW_RENDERFULLCONTENT）；加 feature `Win32_Storage_Xps`；查 API 位置用 `grep -rn "fn <名字>" ~/.cargo/registry/src/*/windows-0.62.2/src/Windows/` |
| 2026-11-30 | T-M4-14 | `RegCreateKeyExW` 被 `Win32_Security` feature 门控（`SECURITY_ATTRIBUTES` 形参），编译报「found an item that was configured out」 | 加 `Win32_Security`；这类「configured out」提示就是缺 feature，别去改 API 名 |
| 2026-11-30 | T-M4-09 | windows 0.62 里 `POINT` 在 `Win32::Foundation`（不是 `Graphics::Gdi`）、`PostMessageW` 第一参是 `Option<HWND>`、`GetWindow(hwnd, GW_OWNER)` 返回 `Result<HWND>`、`HSTRING` 已无 `as_wide()` | 宽字符串自己 `s.encode_utf16().chain([0]).collect()`；不可靠句柄用 `.map(|h| !h.is_invalid()).unwrap_or(true)` 兜 |
| 2026-11-30 | T-M4-09 | 缩略图抓取写了两遍（先按顺序抓一遍再在拼 JSON 时又抓一遍），一次刷新打 24 次 `PrintWindow` | 抓取与拼装一次循环完成；`PrintWindow` 会等目标线程渲染，条数必须有预算（`thumb_budget`，默认 12） |
| 2026-11-30 | T-M4-13 | 加 `Layer::Mission` 后 `plan_covers_every_layer_once` 断言 `plan.len() == 5` 失败；托盘菜单测试也断言 5 项 | 层数/菜单项数断言一律写成 `Layer::ORDER.len()` / 与 `MENU` 长度联动，别写字面量 |
| 2026-11-30 | T-M4-07 | `lifecycle::on_startup` 里托盘 `install()` 被调了两次（补丁追加时没删旧块），第二个托盘图标会覆盖第一个 | 加「唯一入口」类调用后 `grep -c "tray_ui::install"` 复核 |
| 2026-11-30 | T-M4-14 | `ContextMenuConfig` 手写 `impl Default` 与 `derive(Default)` 等价的字段全是默认值 → clippy `derivable_impls` | `#[derive(Default)]` 即可；clippy 会对任何「field: false/None/0」的手写 Default 报这条 |
| 2026-11-30 | T-M5-07 | 内置示例写成 `r#"…"#`，而 JSON 里有 `"#0b1020"` —— `"#` 直接终止了 raw string，编译器把 `0b1020` 当二进制字面量报 `invalid digit for a base 2 literal` | 含 `"#` 的 JSON/HTML 片段一律用 `r##"…"##`，或改 `include_str!` |
| 2026-11-30 | T-M5-08 | 前端 `SceneLayer.size` 同时被 shape/image（`[w,h]`）与 particle（`number`）使用，`l.size ?? 2` 推成 `number | [number,number]` → TS2322 | 用一个 `pair(v,d)` 归一函数分别取值，别在联合类型上直接索引 |
| 2026-11-30 | T-M5-01 | `ConfigPatch` 原本没有合并方法，`apply_patch` 里手写 6 段 `if let Some`；写测试时无从下手（要碰全局 `ENGINE`） | 合并逻辑做成纯方法 `ConfigPatch::merged(self, base)`，实现与测试共用同一份 |
| 2026-11-30 | T-M5-12 | 前端播放列表字段猜成 `interval`/`shuffle`，后端是 `intervalSec`/`order`（`Order::Sequential|Shuffle`）—— serde 静默丢字段，界面看着能点但不生效 | 前后端字段以 Rust 结构体为准，先 `grep "pub struct Playlist" -A 8` 再写 TS interface |
| 2026-11-30 | T-M5-02 | `platform::FileDialog` 只有 `pick_image`，壁纸要选视频/网页/场景，直接调 `open_file` 报 `no method named open_file` | trait 加 `pick_file(title, filters)` 并给默认实现回落 `pick_image`，win32 侧用 `lpstrFilter` 拼「名\0模式\0\0」 |
| 2026-11-30 | T-M5-01 | `with_state(|st| st.slots.iter_mut().find(..).or_else(|| st.slots.iter_mut()..))` 两次可变借用 → E0500 | 先 `position` 取索引，再 `&mut st.slots[i]` |

## M6（主题与多屏）
- **`re.sub` 回调取 `m.group(1)` 抛 `IndexError: no such group`**：替换颜色时把模式写成 `"\s*(#[0-9a-fA-F]{3,8})"`，第一组是整体，回调里 1 号组不存在。改为模式只留一个捕获组 `"([#][0-9a-fA-F]{3,8})"`。
- **`ThemeConfig::normalized` 借用冲突（E0502）**：先写「`for (slot, fallback) in [( &mut self.primary, &self.primary ), …]`」会同时可变与不可变借用同一结构体字段。改用 `macro_rules! fix!` 逐字段展开，每行只借一个字段，再回读预设值。
- **`theme_reset` 触发 `clippy::field_reassign_with_default`**：`let mut n = Default::default(); n.motion = …`。改成结构体更新语法 `ThemeConfig { motion: …, ..Default::default() }`。
- **`displays::sync_with` 触发 `clippy::if_same_then_else`**：``if a.len()!=b.len() {changed=true} else if zip.any(...) {changed=true}`` 两分支同体。合并为一个 `||` 条件。
- **`list()` 的 `sort_by` 触发 `clippy::unnecessary_sort_by`**：`b.saved_at.cmp(&a.saved_at)` 降序排序改用 `sort_by_key(|p| Reverse(p.saved_at))`。
- **`AppConfig` 加字段后 `Default` 漏填（E0063）**：`missing field displays in initializer`。凡是给 `AppConfig` 加字段，`impl Default for AppConfig` 的手写 `Self { … }` 必须同步，编译器不会提醒。
- **`getCurrentWindow().currentMonitor()` 不存在（TS2339）**：Tauri 2 的 `currentMonitor` 是 `@tauri-apps/api/window` 的**顶层导出**，不是 `Window` 实例方法。改成 `import { currentMonitor as getMonitor } from "@tauri-apps/api/window"`。

## M7（发布运营）
- **`REG_SAM_FLAGS` 找不到（E0425）**：它属于 `windows::Win32::System::Registry`，不是 `Foundation`。写 `delete_value(..., access: REG_SAM_FLAGS)` 时要单独 import。
- **`bundle.externalBin` 让本地构建直接失败**：`resource path binaries/desop-watchdog-aarch64-apple-darwin doesn't exist`，`cargo test` 被 tauri-build 拦死。在 `build.rs` 里检测 sidecar 缺失并用 `std::env::set_var("TAURI_CONFIG", r#"{"bundle":{"externalBin":[]}}"#)` 覆盖后再 `tauri_build::build()`。
- **`AppConfig` 连续加字段（onboarded/portable/guard/autostart/displays）**：三次 E0063，都是忘了同步手写 `impl Default`。加字段的固定动作：结构体 + Default + 序列化测试三处一起改。
- **`unsafe` 门禁拦截**：`app/uninstall.rs` 直接 `use windows::Win32::System::Registry::RegDeleteTreeW`、`daemon/watchdog.rs` 直接 `OpenProcess`，`xtask check-unsafe` 报「platform/ 外出现 Win32 直接调用」。把两者下沉为 `platform::registry_purge_key` / `platform::pid_alive`，app 层只调门面。
- **`clippy::assertions_on_constants`**：`assert!(MAX_SPAWN_FAILURES > 5)` 里两边都是常量 → 报错。改成 `const { assert!(MAX_SPAWN_FAILURES > 5) };`，仍是编译期检查且不再触发 lint。
- **`fn start(app: &AppHandle)` 未使用参数**：守卫只需要 `current_exe()`，不需要 `app`。clippy `-D warnings` 直接 fail，改 `_app` 并保留签名（命令层统一形状）。
- **JSX 同一元素重复 `style` 属性（TS17001）**：`<div style={C.opt(x)} style={{marginBottom:0}}>`。合成一个对象 `style={{ ...C.opt(x), marginBottom: 0 }}`。
- **`Preset` 索引 `PRESETS`（TS7053）**：`Record<"contrast"|"dark"|"glass"|"light", Theme>` 不含 `custom`，用 `Preset[]` 遍历就报错。改 `Object.keys(PRESETS) as Array<Exclude<Preset,"custom">>`（M6 同款坑，第二次踩）。
- **`&bat.to_string_lossy()` 放进 `args([...])` 触发 E0716**：临时 `Cow` 在数组里活不过语句。先 `let bat_arg = bat.to_string_lossy().to_string();` 再取 `&bat_arg`。
- **`mod tests` 之后追加代码**：`items after a test module` 编译错误。xtask 里新函数必须插在 `#[cfg(test)] mod tests` 之前。
- **`cfg.version` 是 u32**：想拿版本号做更新比较时误用配置版本字段（`.is_empty()` 报 E0599）。版本唯一源是 `VERSION` 文件 → `env!("CARGO_PKG_VERSION")`。
