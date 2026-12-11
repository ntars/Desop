# Desop Change Log

版本变更遵循[语义化版本](https://semver.org/lang/zh-CN/)与 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/) 结构。

**版本唯一真相是 [`VERSION`](./VERSION) 文件**，本文件的白名单条目须与其一致。

---

## [未发布]

### 计划中

- M7：打包与交付（安装器、自动更新、发布产物）
- Win32 运行期实机验收（开发机为 macOS，所有运行期结论待 Windows 环境确认）

---

## [1.0.0] - 2026-12-11（Rust + Tauri 重写，首个正式版）

> 从零重建的新仓库。M0–M7 累计 **85 张任务卡**全部代码落地，`cargo run -q -p xtask -- gate` → **ALL PASS**。
>
> 内部迭代期间本文件曾以 `0.0.1` 记这个仓库；该号**从未发布**（无 tag、无安装包产物），按全局版本规则收敛为 `1.0.0`，不保留 `0.0.1` 作为发布条目。

### 这个产品是什么

为 Windows 提供一套 macOS 风格的桌面：底部程序坞、顶部菜单栏、桌面小组件与灵动岛，外加一个壁纸引擎。

它是**单个普通用户态程序**（Tauri 2 打包），不是系统级替换：**不替换系统组件、不注入系统进程、不改注册表外观项**。不想用了关掉就恢复原桌面，系统一个字节都没被改动。

### 五个部件

| 部件 | 位置 | 独立开关 |
|---|---|---|
| Dock | 屏幕底 / 左 / 右 | 有 |
| 菜单栏 | 屏幕顶部全宽 | 有 |
| 桌面小组件 | 桌面层（嵌入 WorkerW） | 有 |
| 灵动岛 | 屏幕顶部居中 | 有 |
| 壁纸引擎 | 桌面层 | 有 |

五个部件共用一个编排器（五层 ORDER + `register` / `ordered` / `destroy_all`），任何一个都能单独关掉而不影响其余四个——这是它被称为「一个程序」而不是「五个程序」的唯一理由。

### 首次发布包含的能力

- **Dock**：图标行、放大效果、运行中标记、固定与拖放、逐屏位置（底 / 左 / 右）。
- **菜单栏**：全宽顶栏、活动窗口菜单、系统托盘图标、时钟与状态项。
- **桌面小组件**：嵌入 WorkerW 层的桌面层组件，随壁纸层一起被系统置换。
- **灵动岛**：顶部居中胶囊，按事件展开 / 收起，手势与热区可配。
- **壁纸引擎**：桌面层视频 / 静帧壁纸，逐屏独立。
- **主题与多屏**：亮暗自动跟随 + 自定义强调色；逐屏配置与快照，显示器热插拔后按屏恢复；Per-Monitor DPI V2。
- **工程设施**：`xtask` 门禁（`fmt` / `clippy` / `test` / `version` / `acceptance` / `unsafe`）、视觉基线、验收脚本、命令行组件开关、守护进程与看门狗。

### 实测（本版发布时现场跑出）

- `cargo run -q -p xtask -- gate` → **ALL PASS**（`fmt` / `clippy` / `test` / `version` / `acceptance` / `unsafe` 六项）
- 单元测试：`cargo test --workspace` → **288 passed / 0 failed**（macOS 实跑）
- 规模：Rust **17426 行**、前端 **6119 行 TypeScript**

### 诚实标注：运行期未在 Windows 上验收

开发机是 macOS，**Win32 API 无法在本机编译验证**，因此：

- 所有运行期结论（Dock 是否真的贴住任务栏、WorkerW 嵌入是否稳定、DPI 切换是否跟手）都标「待 Windows 环境验证」，不写成「已完成」。
- 本版**没有发布安装包产物**：M7 的打包与签名流程需要 Windows 环境与代码签名证书，两者当前都不具备。

这一条不因为门禁全绿而改写——门禁只证明代码自洽，不证明它在 Windows 上表现正确。

### 已知限制

- **仅 Windows**（10 / 11）。macOS / Linux 不构建。
- 不做完整的 Wallpaper Engine 场景格式兼容（那是重写一个引擎）；只支持视频与静帧壁纸。
- 自动更新未接（需要签名与发布通道）。

### Added — M0 定基（5 卡）

- 仓库从零重建，`cargo xtask gate` 可跑通；旧两代代码全部移出（Go 版归档至 `attic/go-2026-11/`，Python 版归档至外部目录）
- Tauri 2 骨架、主入口、门禁与状态文件

### Added — M1 平台抽象（7 卡）

- `DesktopLayer` / `TaskbarCtl` / `WindowMgmt` / `FullscreenWatch` / `DpiCtl` 五组平台接口 + stub 实现
- 窗口编排骨架（`app/orchestrator.rs`）：五层 ORDER + `register` / `ordered` / `destroy_all`
- 桌面层嵌入（Progman → `0x052C` → WorkerW 兄弟 → `SetParent` → 铺虚拟屏）
- 嵌入鲁棒性：2s 看护线程，宿主 WorkerW 消失自动重嵌；`workerw_count` 诊断
- 点击穿透与不抢焦点（`WS_EX_NOACTIVATE` + `WS_EX_TOOLWINDOW` + `skip_taskbar` + `focused(false)`）
- 全屏检测（`SetWinEventHook` 事件 + 矩形比对）
- DPI 感知：`SetProcessDpiAwarenessContext` Per-Monitor V2，建窗之前调用

### Added — M2 Dock（15 卡）

- Dock 窗口（底部居中、无边框、`skip_taskbar`、`HWND_BOTTOM`）
- 图标提取（`SHGetFileInfoW` → HICON → DIB section → RGBA）
- 图标 mac 化（Lanczos3 放大到 128 + 圆角 28px）
- 布局与尺寸（栏高 = 图标 + 16 / 间距 0.18 / 圆角 0.22）
- 启动（`ShellExecuteW`）、运行状态检测（`EnumWindows` → pid → `QueryFullProcessImageNameW`，三级匹配）
- 四态点击（`activate::toggle`：not_running / restored / minimized / foregrounded）
- 放大动画（三曲线 spring / ease / linear，1.5×，可配置）
- 拖拽排序（HTML5 drag + `reorder_items`）
- 位置切换（底部 / 左 / 右，三方向渲染）
- 自动隐藏（三模式；fullscreen 由后端 500ms 轮询广播 `dock:fullscreen`）
- 自定义图标（`GetOpenFileNameW` → `image::open` → macify，失败回退程序图标）
- 分组折叠（`group_runs` 相邻同组合并 + 堆叠图标 + 数量角标）
- 最小化到 Dock（`SW_HIDE` 隐藏 + toggle 二次枚举恢复）

### Added — M3 菜单栏（13 卡）

- 菜单栏窗口（高 20–48 可配、顶部全宽、`always_on_top`、无边框）
- 前台应用跟踪（`SetWinEventHook` `EVENT_SYSTEM_FOREGROUND` + 轮询降级 → `menubar:foreground`）
- 前台应用菜单（`GetMenu` + `GetMenuStringW` + `MENUITEMINFOW` 状态位）
- 五项状态项（时间 / 电池 / 音量 / 网络 / 输入法，1s 轮询 + 事件推送）
- 状态项开关与拖拽排序（prefs 落盘保序）
- 隐藏原任务栏（`Shell_TrayWnd` + `Shell_SecondaryTrayWnd` + `ShowWindow`；Dock 加「开始」入口）
- 任务栏鲁棒性（1s 看门狗：目标状态 = `!全屏`；`RunEvent::Exit` 恢复）
- 小组件窗口（全屏透明置底窗口 + `SetWindowRgn` 裁剪成矩形并集，不挡桌面图标）

### Added — M4 灵动岛 + 托盘 + 手势 + 窗口管理（14 卡）

- 灵动岛（顶部居中、折叠/展开、事件推送）
- 托盘图标与菜单、单实例锁
- 触控板手势（Precision Touchpad API）
- 窗口管理（贴边、最大化、跨屏移动）

### Added — M5 壁纸引擎 + 文件架（12 卡）

- 壁纸引擎（自有 JSON 场景格式：图层 + 动画，**不兼容** Wallpaper Engine 的 `scene.pkg`）
- 视频壁纸渲染器与 Web 壁纸渲染器
- 文件架（拖入即暂存，Dock 右侧）
- 配置原子写（临时文件 + rename）

### Added — M6 主题与多屏（11 卡）

- 主题层（`app/theme.rs`）：亮/暗自动跟随、自定义强调色
- 多显示器：逐屏配置、快照（`app/snapshots.rs`）、显示器热插拔（`app/displays.rs`）
- Per-Monitor DPI V2 补全：壁纸窗口 `ScaleFactorChanged → new_inner_size` 建议矩形重设；设置页显示当前 `devicePixelRatio`
- 命令行组件开关（`app/cli.rs`）、守护进程与看门狗（`daemon/`）

### Added — M7 发布运营（8 卡）

- 打包与交付骨架：`xtask package`、安装器配置、发布产物清单
- `sync-version` 单一真源同步：`VERSION` → `Cargo.toml` / `tauri.conf.json` / `ui/package.json`（`--check` 模式供门禁调用）
- 验收台账与 `check-unsafe` 门禁：`unsafe` 块新增必须逐条登记
- 发布说明模板与回滚说明（回滚 = 关掉程序，无系统残留需清理）

> M7 的**产物与运行期验收**没有完成：签名需要证书，安装器需要在 Windows 上跑一遍。卡片「代码落地」不等于「可发布」，两者在 `PROGRESS.md` 中分开记。

### Added — 工程设施

- 单元测试：源码共 **293 个** `#[test]`，macOS 上实跑 **288 个全通过**；差的 5 个在 `platform::win32` 下，被 `#[cfg(windows)] pub mod win32` 排除，只在 Windows 目标编译（M6 收口时实跑 165 个，M7 补发布链与系统层用例）
- 口径说明：此前 README / 状态报告里的「290」是 `#[test]` 属性的旧计数，既不是当前属性数（293），也不是实跑数（288）。本版起统一按「实跑数」写，并注明 Windows 专属用例的差额，避免同一仓库出现两个都对不上的数字
- `xtask` 门禁：`cargo run -q -p xtask -- gate` → ALL PASS
- 视觉基线（`docs/visual-baseline/`）、验收脚本（`scripts/acceptance/`）

### Notes

- **不修改系统文件、不写外观注册表项、不注入进程**；关闭即恢复原桌面
- 运行时第三方依赖仅 Rust crates，全部宽松许可；详见 [`THIRD-PARTY.md`](./THIRD-PARTY.md)

---

## 归档记录（旧两代实现，代码已移出本仓库）

### [0.2.0] — Python + PySide6 版（已归档）

#### Added

- 纯 Python + PySide6 Windows 用户态实现：Dock、顶部栏、桌面小组件、灵动岛、托盘与设置窗口
- 统一设计令牌层、配置持久化、CLI 组件开关与只读系统状态采样
- 灵动岛 loopback 本地事件接口，支持第三方推送与离线默认配置
- `tools/release.py` 生成 `BUILD_INFO.txt` + `SHA256SUMS`
- `desop doctor --bundle`、`desop update check`、配置迁移与弃用矩阵
- M0–M6 开发手册流水线：阶段门禁、任务卡 A/B/C/D 协议、docs_guard 与发布工具

#### Changed

- 版本号唯一真相统一到 `VERSION` 文件
- CI 迁移到 Windows runner，三件事（lint + 纯逻辑 / offscreen GUI / docs guard）

#### Fixed

- 可选灵动岛 API 端口冲突不再阻塞桌面外壳启动
- 修正托盘回调解码（`lParam` 低位），隔离托盘菜单命令与控制 ID
- 修正设置对话框消息作用域、关闭后残留 stop 事件、Win32 监视器回调指针安全违规
- Dock 图标尺寸改为跟随宿主显示器 DPI，不再假设全局 96 DPI
- 未变更的桌面部件不再重绘：仅在内容或几何变化时 invalidate

### [0.1.0] — 纯 Go 标准库版（已归档至 `attic/go-2026-11/`）

#### Added

- `desop.exe selftest`：3 秒空闲窗口内测量工作集与空闲重绘帧数，输出 CPU / 内存 / 闪烁 PASS/FAIL
- 首运行配置生成、`desop.exe stop` 信号、loopback API 端口回退、Dock 启动弹跳、日历小组件、前台标题全局菜单
- `scripts/acceptance.ps1` 生成 Windows CLI / 配置 / loopback API 的 PASS/FAIL 证据

#### Fixed

- 修正 `MIB_IFROW` 字段偏移与 CPU 利用率算式（按公开 Win32 语义）
- 修正托盘图标 `NOTIFYICONDATAW` 尺寸/版本与线程内消息泵，设置对话框不再劫持宿主消息
- 修正组件窗口消息被过滤、移除可能崩溃 GUI 的递归窗口过程 owner 查找
- 建窗前统一注册全部组件窗口类；Dock 窗口几何修正，放大图标不越界、点击映射正确
- 补全 top bar 与 Dock 自动隐藏的保守全屏检测

---

[未发布]: https://github.com/ntars/Desop/compare/1.0.0...HEAD
[1.0.0]: https://github.com/ntars/Desop/releases/tag/1.0.0
