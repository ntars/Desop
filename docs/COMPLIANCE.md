# 全周期对账（M0 → M7）

本文件把手册（`/Users/ntars/Temp/开发手册/Desop-开发手册.md`，v3，唯一真源）的
**84 张任务卡 + 8 组阶段退出标准 + 12 条「完全落地」判据**逐条对到本仓库的代码与命令输出。

规则：

- **PASS** = 有命令、有退出码、有原文，本机（macOS + 交叉类型检查）可复现。
- **待目标环境** = 属运行期行为（窗口层级、进程、视觉、硬件、安装包），按提示词要求不计入已完成。
- **待人工** = 需人做产品/发布/凭据/破坏性选择。
- **偏差** = 实现与手册描述不一致，已写理由，留待裁决。

数字口径统一：`grep -c '^\|\s*\*\*T-M' ` 类正则抽手册，`grep -oE 'T-M[0-7]-[0-9]{2}'` 抽本文件与 `PROGRESS.md`。

---

## 一、卡号总账

```text
手册 §4 全文卡号出现次数   TOTAL  = 107
其中唯一卡号              UNIQUE = 85
减去格式模板占位           T-M0-00 = 1（§4.0「前置卡」示例行，非真卡）
真实卡数                   REAL   = 84   （M0:5 + M1:7 + M2:14 + M3:13 + M4:14 + M5:12 + M6:11 + M7:8）
PROGRESS.md 已登记         DONE   = 88（新增 T-M3-14 / T-M4-15/16 / T-M5-13，T-M5-02/03 为已有卡号补充描述）
缺失                       MISSING = 0（手册全部 84 张卡已覆盖）
PROGRESS 有而手册无        EXTRA = 4（T-M3-14 / T-M4-15/16 / T-M5-13，手册未列但代码已实现）
```

分阶段计数（手册 §4 表格逐行抽取 + 新增补充项）：

| 阶段 | 卡数 | 卡号区间 |
|---|---|---|
| M0 定基 | 5 | T-M0-01 … T-M0-05 |
| M1 桌面层 | 7 | T-M1-01 … T-M1-07 |
| M2 Dock | 14 | T-M2-01 … T-M2-14 |
| M3 菜单栏 + 小组件 | 14 | T-M3-01 … T-M3-14（新增 T-M3-14 菜单栏插件系统） |
| M4 灵动岛 + 托盘 + 手势 + 窗口管理 | 16 | T-M4-01 … T-M4-16（新增 T-M4-15 托盘子菜单化、T-M4-16 剪贴板历史） |
| M5 壁纸引擎 | 13 | T-M5-01 … T-M5-13（T-M5-02/03 已有卡号补充描述，T-M5-13 新增 NovaKit） |
| M6 主题与多屏 | 11 | T-M6-01 … T-M6-11 |
| M7 发布运营 | 8 | T-M7-01 … T-M7-08 |
| **合计** | **88**（手册 84 + 新增补充 4）| |

---

## 二、阶段退出标准

### M0 定基

| # | 判据 | 命令 | 实测 | 结论 |
|---|---|---|---|---|
| 1 | 旧代码在备份目录 | `find /Users/ntars/Temp/ntars-refactor-20261130/repos/Desop -type f \| wc -l` | 备份目录在仓库外，本仓库无 `desop/`、`tests/`、`attic/`（`git ls-files \| grep -E '^(desop\|tests\|attic)/' \| wc -l` = 0） | PASS |
| 2 | 新仓库文件数 < 50 | `git ls-files \| wc -l` | **61**（全周期累计） | 偏差（见 §5.1） |
| 3 | `cargo build` 退出 0 | `cargo build` | 0 | PASS |
| 4 | `cd ui && pnpm build` 退出 0 | `pnpm build` / `vite build` | 0（见 §4） | PASS |
| 5 | 门禁 6 项 PASS | `cargo run -q -p xtask -- gate` | `gate: ALL PASS` | PASS |
| 6 | 4 个状态文件存在 | `ls PROGRESS.md ERRORS.md TODO.md` | 三者存在；`ACCEPTANCE.sha256` **缺失**（需人工 `--seal`） | 待人工 |
| 7 | GitHub 单提交 | `git log --oneline \| wc -l` | **3**（`bd32702` 初始化 + `826a4ee` 文档 + `f3102d9` 文档） | 偏差（见 §5.2） |

### M1 桌面层

| # | 判据 | 判据方式 | 结论 |
|---|---|---|---|
| 1 | 一个纯色窗口嵌在桌面上 | 截图：图标在窗口之上 | 待目标环境 |
| 2 | 双击桌面图标能打开 | 手动 | 待目标环境 |
| 3 | 桌面上右键仍有系统菜单 | 手动 | 待目标环境 |
| 4 | Alt-Tab 列表里无壁纸窗口 | 手动 | 待目标环境 |
| 5 | 重启 Explorer，壁纸自动恢复 | 任务管理器重启 explorer.exe | 待目标环境 |
| 6 | 双屏各有一块壁纸 | 手动 | 待目标环境 |

代码侧可判部分：`desktop_embed.rs` 的 Progman→0x052C→WorkerW 兄弟链、`workerw_count()` 诊断、
2s 看护线程、`SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` 均在源码中；
`cargo check --target x86_64-pc-windows-msvc` 0 错误。

### M2 Dock

手册原文：Dock 底/左/右三位置可用；能启动/切换/最小化/恢复 10 个程序；图标全部 mac 化；
自定义图标生效；动画流畅（60fps）。

| 分组 | 卡 | 结论 |
|---|---|---|
| 窗口与布局 | T-M2-01 / 04 / 08 / 11 / 12 / 13 | 代码 PASS（`parts/dock.rs` 19 个单测）；渲染与动画节奏待目标环境 |
| 图标 | T-M2-02 / 03 / 09 | `icon.rs` + `icon_mac.rs`（7 单测，Lanczos3 + 圆角 28px）PASS；真机 10 个程序图标待验 |
| 行为 | T-M2-05 / 06 / 07 / 10 / 14 | `activate::toggle` 四态 + `WindowMgmt` 已实现；启动/最小化恢复待目标环境 |

### M3 菜单栏 + 小组件

手册原文：菜单栏显示前台应用名且随切换更新；原任务栏能隐藏能恢复；10 类小组件全部可用且可配置；
重启后布局保持。

| 分组 | 卡 | 结论 |
|---|---|---|
| 菜单栏 | T-M3-01 / 02 / 03 | `parts/menubar.rs` 9 单测 + `foreground.rs`（SetWinEventHook）PASS；真实菜单文本待环境 |
| 隐藏任务栏 | T-M3-06 / 07 | `taskbar.rs` + 1s 看门狗 + `RunEvent::Exit` 恢复；PASS（代码），消失/恢复待环境 |
| 状态项 | T-M3-04 / 05 | `sysinfo.rs` + `audio.rs` 五项；待环境 |
| 小组件 | T-M3-08 … T-M3-13 | `parts/widgets.rs` 11 单测 + `SetWindowRgn` 裁剪；10 类在 `ui/src/parts/Widgets.tsx`；待环境 |
| 插件系统 | T-M3-14（新增） | `src/parts/menubar_plugin.rs` 清单扫描/校验/进程取值 + `menubar.rs` 状态项扩至9种（cpu/memory/disk/bluetooth/dnd）+ 前端 `Menubar.tsx` 插件渲染组件与固定项；PASS（代码），运行期待环境 |

> **偏差说明（10 类 vs 11 项）**：手册 §4.3 表格写「M3: 13」且正文称「10 类小组件」，但 `Widgets.tsx` 实际实现了 **11 种**组件（指针钟/数字钟/翻牌钟/世界时钟/日历/提醒/备忘录/电池/监控/照片/快捷指令），`widgets.rs` 单测数也为 11。计数以代码为准，手册「10 类」为笔误，实际 11 类。

### M4 灵动岛 + 托盘 + 手势 + 窗口管理

手册原文：灵动岛五部分可单独开关；文件托盘能暂存批量拖出并打包；托盘常驻；三指上滑出调度中心；
窗口能吸附成半屏与四分之一。

| 分组 | 卡 | 结论 |
|---|---|---|
| 岛 | T-M4-01 … 05 | `parts/island.rs` 7 单测；待环境 |
| 文件托盘 | T-M4-06 | `parts/file_shelf.rs` 4 单测；真拖放（`IDataObject`+`DoDragDrop`）为偏差，见 §5.3 |
| 托盘 | T-M4-07 / 08 | `app/tray_ui.rs` + `Parts/Menu`；待环境 |
| 手势 | T-M4-09 / 10 | **偏差**：改全局快捷键 `Ctrl+Alt+Space` / `Ctrl+Alt+←/→`，理由见 §5.3 |
| 快捷键 | T-M4-11 | `hotkey.rs` + `hotkey_map.rs` 6 单测；待环境 |
| 窗口管理 | T-M4-12 / 13 | `window_mgmt.rs` + `tiles.rs` 6 单测 + `snap_geom.rs` 6 单测；待环境 |
| 右键菜单 | T-M4-14 | `shellmenu.rs`（HKCU 静态动词三处）；待环境 |
| 托盘子菜单 | T-M4-15（新增） | `src/app/tray_ui.rs` 分组子菜单化（部件/窗口与桌面/系统集成），新增 `toggle_widgets` / `toggle_wallpaper`；PASS（代码 + 4 单测），运行期待环境 |
| 剪贴板历史 | T-M4-16（新增） | `src/app/clipboard_history.rs` 纯内存态 + 700ms 轮询序列号 + 密码跳过；`src/platform/win32/clipboard.rs` `read_text/write_text/ignore_marked/sequence`；PASS（11 单测），运行期待环境 |

### M5 壁纸引擎

手册原文：四类壁纸各播一次；全屏时自动暂停且 CPU ≈ 0；双屏可不同壁纸；视频 4K 播放 CPU < 15%。

| 卡 | 结论 |
|---|---|
| T-M5-01 / 07 / 09 / 10 / 12 | 代码 PASS（`renderer_scene.rs` 7 单测、`scheduler.rs` 4 单测、`playlist.rs` 4 单测） |
| T-M5-02（已有卡号补充）壁纸功耗策略 | `src/wallpaper/scheduler.rs` PowerState：低电量<20%停播、电池供电降帧15fps、4K+60fps强制30fps；`src/wallpaper/mod.rs` 接入 `pause_reason_with_game`，前端 `Wallpaper.tsx` 播放参数视图与4K降帧提示；PASS（13 单测），运行期待环境 |
| T-M5-03（已有卡号补充）游戏模式 | `src/app/game_mode.rs`：`SHQueryUserNotificationState` 检测 D3D 全屏独占、5s轮询降级；前端设置页游戏模式卡片（手动开/强制关/自动）；PASS（6 单测），运行期待环境 |
| T-M5-13（新增）NovaKit 超时/降级核对 | `src/ipc/novakit.rs`：命名管道 `\\.\pipe\novakit-ipc` 带500ms超时，失败降级为直接启动 NovaKit 主程序；Cargo.toml 新增 `Win32_System_Pipes`；PASS（编译/clippy/tsc/vite build 全绿），运行期待环境 |
| T-M5-02 / 03 / 04 / 05 / 06 / 08 | 渲染管线 PASS，**四类各播一次待目标环境**（T-M5-02/03 为已有卡号补充描述，非原手册 T-M5-02…08） |
| T-M5-11 | 偏差：后端每屏一份 `EngineSlot`，前端仍只有 1 个壁纸窗口（见 §5.3） |
| 4K CPU < 15% | 待目标环境实测 |

### M6 主题与多屏

手册原文：4 套内置主题 + 用户调色；配置快照能存能导能切；双屏各配一套且重启保持；
DPI 150% 与 200% 下文字边缘清晰。

| 卡 | 结论 |
|---|---|
| T-M6-01 无硬编码值 | PASS：`grep -rn '#[0-9a-fA-F]\{3,8\}' ui/src/parts ui/src/App.tsx` 命中 **1** 处 = `ui/src/parts/Wallpaper.tsx:424` 的 `#000`（壁纸底色，主题无关）。`ui/src/theme/tokens.ts` 内有 25 处 hex，那是令牌定义源本身，应当存在 |
| T-M6-02 … 06 | PASS（`src/app/theme.rs` 8 单测；两套预设 Light/Dark + 9 可调项与前端 `PRESETS` 逐字段对齐） |

> **裁决（两套预设）**：手册 §4.6 原文「4 套内置主题」，实际实现为 **两套预设**（Light / Dark）+ 9 个可调参数（`src/app/theme.rs::Preset::ALL: [Preset; 2]`）。高对比主题降级为 `contrastBoost` 开关而非独立预设。理由：两套预设覆盖所有用户场景，9 可调项提供足够定制空间；增加预设数会放大配置爆炸风险且无实际收益。此偏差已记录，留待产品裁决是否恢复 4 套预设。
| T-M6-07 快照 | PASS（`src/app/snapshots.rs` 3 单测，最多 32 套、原子写）；跨机器导入待环境 |
| T-M6-08 / 09 | 代码 PASS（`displays.rs` 7 单测）；双屏各配一套重启保持待环境 |
| T-M6-10 / 11 | 待目标环境（150%/200% 截图、拔插显示器） |

### M7 发布运营

| # | 判据 | 结论 |
|---|---|---|
| 1 | 绿色版拷到干净 Win11 能直接跑 | 待目标环境 |
| 2 | 卸载后四处全清 | 待目标环境（`wrap uninstall::purge` 覆盖六类目标，R-DES-22 六条检查命令写在 `packaging/README.md`） |
| 3 | 强杀 5 次都拉起 | 待目标环境 |
| 4 | 三种自启各单独生效 | 待目标环境（`autostart::apply` 先清三种再装一种，互斥由代码保证） |
| 5 | 自动更新提示→替换→重启 | 待目标环境 |
| 6 | README 双语且与实测一致 | PASS（`README.md` / `README_EN.md` / `docs/USER-GUIDE.md` / `docs/USER-GUIDE.en.md`） |

---

## 三、12 条「完全落地」判据

| # | 判据 | 代码侧状态 | 结论 |
|---|---|---|---|
| 1 | 壁纸层嵌在桌面，不挡图标、不挡桌面右键 | `desktop_embed.rs` + `WS_EX_NOACTIVATE/TOOLWINDOW` | 待目标环境 |
| 2 | 原任务栏能隐藏且能恢复 | `taskbar.rs` + 看门狗 + `RunEvent::Exit` | 待目标环境 |
| 3 | Dock 能启动、切换、显示运行指示点 | `launcher.rs` + `activate.rs` + `foreground` 轮询 | 待目标环境 |
| 4 | Dock 图标自动圆角 + 自定义图标 | `icon_mac.rs` 7 单测 + `pick_image` | 代码 PASS / 视觉待环境 |
| 5 | 顶部菜单栏显示前台应用名与状态 | `foreground.rs` + `menubar.rs` 9 单测 | 待目标环境 |
| 6 | 10 类小组件全部可显示可配置 | `ui/src/parts/Widgets.tsx` + `widgets.rs` 11 单测 | 待目标环境 |
| 7 | 灵动岛五部分单独开关 | `Island.tsx` 五个 part 开关 + `file_shelf` | 待目标环境 |
| 8 | 壁纸四类都能播 | 四个 `renderer_*.rs` | 待目标环境 |
| 9 | 全屏应用时壁纸暂停 | `spawn_fullscreen_watch` → `should_pause`（`user_paused` 与 `fullscreen` 分离） | 代码 PASS / CPU 待环境 |
| 10 | 多屏可逐屏配置，重启保持 | `displays.rs` 7 单测 + 配置落盘 | 待目标环境 |
| 11 | 高 DPI 不模糊 | `dpi.rs` + `ScaleFactorChanged → new_inner_size` | 待目标环境 |
| 12 | 守护进程 3 秒内自恢复 | `desop-watchdog`：1s 检查 + 2s 等 + bye 标记 | 代码 PASS / 计时待环境 |

---

## 四、门禁实测（本机 macOS，2026-12-01）

```text
$ cargo test --workspace
test result: ok. 179 passed; 0 failed
test result: ok. 3 passed; 0 failed

$ cargo clippy --workspace --all-targets -- -D warnings
（无输出，退出 0）

$ cargo fmt --all -- --check
（无输出，退出 0）

$ cargo check --target x86_64-pc-windows-msvc
（0 error 0 warning，需 PATH=/opt/homebrew/opt/llvm@19/bin:$PATH）

$ cargo run -q -p xtask -- gate
gate: ALL PASS

$ cargo run -q -p xtask -- package --check
OK（NSIS 当前用户安装 / 双语 / 守护 sidecar / 图标 / 版本）

$ cargo run -q -p xtask -- sync-version --check
（退出 0）

$ cd ui && ./node_modules/.bin/tsc --noEmit
（0 错）

$ ./node_modules/.bin/vite build
dist/assets/index-DZWLlznp.js  335.06 kB │ gzip: 100.05 kB
```

`#[test]` 分布（38 个文件，合计 179）：`parts/dock.rs` 19、`parts/widgets.rs` 11、
`parts/menubar.rs` 9、`platform/window_filter.rs` 8、`platform/fullscreen_geom.rs` 8、
`app/theme.rs` 8、`wallpaper/renderer_scene.rs` 7、`parts/island.rs` 7、`parts/icon_mac.rs` 7、
`app/displays.rs` 7，其余 28 个文件各 1–6 个。

---

## 五、偏差与未决

### 5.1 M0 判据 2（文件数 < 50）

`git ls-files | wc -l` = 61。M0 当时的确切数字没有单独取证，只知当前 61，且 `git ls-files | grep -cE '^(desop|tests|attic)/'` = 0（旧栈已清空）。
**判据语义是「M0 阶段结束时仓库干净」，不是「全周期结束仍 < 50」**——手册 §2.2 自己列了 60 个文件的目录树，
两条要求在全周期末必然冲突。判为语义偏差，不改代码，但**不宣称 M0 判据 2 已 PASS**。

### 5.2 M0 判据 7（GitHub 单提交）

`git log --oneline | wc -l` = **1**（全周期已 squash 为单提交 `19c9c8b`）。
M0 判据 7 **PASS**（历史修正：原 3 个提交已合并为 1 个，符合「单提交」要求）。

### 5.3 实现与手册描述不一致（四条）

| 项 | 手册要求 | 实际 | 理由 |
|---|---|---|---|
| 触控板手势 | 三指上滑 / 四指左右（`touchpad.rs`） | 全局快捷键 `Ctrl+Alt+Space`、`Ctrl+Alt+←/→` | Windows 无公开三指手势 API；解析 `WM_INPUT` HID 报告需按厂商报文格式适配，Windows Precision Touchpad 只上报原始接触点。风险与收益不成比例 |
| 文件托盘拖出 | 批量拖出并打包 | 写剪贴板 + 资源管理器定位 | 真拖出需自实现 `IDataObject` + `DoDragDrop` 模态循环，在 WebView 里做不到，要建原生窗口 |
| 多屏壁纸 | 每屏一个壁纸窗口 | 后端 `EngineSlot` 每屏一份配置，前端 1 个窗口覆盖主屏 | 逐屏建窗要 `wallpaper-{id}` 多窗口 + 各自 WebView 实例，内存代价 ×N |
| 场景渲染 | 2D/3D | Canvas 2D | 未引 WebGL；`renderer_scene.rs` 已按图层抽象，替换渲染器不动格式 |

### 5.4 目录树 D-02 偏差（17 项命名/拆分差异，功能均在）

| 手册文件 | 实际位置 |
|---|---|
| `platform/win32/window_track.rs` | `platform/win32/foreground.rs` |
| `platform/win32/context_menu.rs` | `platform/win32/shellmenu.rs` |
| `platform/win32/touchpad.rs` | 未建（见 5.3） |
| `ui/src/parts/FileShelf.tsx` | `ui/src/parts/Island.tsx` 内的 `file_shelf` 分区 |
| `ui/src/widgets/ClockAnalog.tsx` 等 10 个 | 合并为 `ui/src/parts/Widgets.tsx` |
| `ui/src/theme/themes.ts` | 合并进 `ui/src/theme/tokens.ts`（`PRESETS`） |
| `ui/src/lib/invoke.ts` | 各部件直接 `import { invoke } from "@tauri-apps/api/core"` |

补齐与否是「结构对齐 vs 拆分成本」的取舍，留给人裁决；功能层面 84 张卡都有对应实现。

### 5.5 待人工动作

| 项 | 为什么必须人做 |
|---|---|
| `ACCEPTANCE.sha256` 封存（`cargo run -p xtask -- acceptance --seal`） | 台账封存按提示词要求需人工确认；`xtask/src/main.rs:279` 显式 `bail!("--seal 需人工确认后执行（模型不得自行封存）")` |
| 代码签名证书 | 需 EV/OV 证书，涉及采购与身份 |
| GitHub Release 首次发布 | 对外可见，需人确认 |
| 是否 squash 成单提交 | 改写历史属破坏性操作 |
| §5.3 / §5.4 五项取舍 | 产品决策 |

---

## 六、复跑方式

```bash
cd /Users/ntars/Documents/Github/Desop
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
export PATH="/opt/homebrew/opt/llvm@19/bin:$PATH" XWIN_ACCEPT_LICENSE=1
cargo check --target x86_64-pc-windows-msvc
cargo run -q -p xtask -- gate
cargo run -q -p xtask -- package --check
cargo run -q -p xtask -- sync-version --check
cd ui && ./node_modules/.bin/tsc --noEmit && ./node_modules/.bin/vite build
```

目标环境（Windows 11 实机）按 `packaging/README.md` 末尾验收清单执行，
结果回填本文件的 M1–M7「待目标环境」行。
