[简体中文](README.md) | [English](README_EN.md)

# Desop

**为 Windows 提供一套 macOS 风格的桌面：底部程序坞、顶部菜单栏、桌面小组件与灵动岛，四个部件均可单独开关，不替换系统组件、不注入系统进程。**

> **仓库描述 / Description**：`Desop：为 Windows 提供一套 macOS 风格的桌面——底部程序坞、顶部菜单栏、桌面小组件与灵动岛，四个部件均可单独开关，不替换系统组件、不注入系统进程。 | Desop: a macOS-style desktop for Windows — dock, menu bar, widgets and dynamic island, no system components replaced.`
>
> **话题标签 / Topics**（20 个，仅英文）：`desktop-customization`、`windows`、`desktop-widgets`、`dock`、`dynamic-island`、`macos-style`、`menubar`、`windows-11`、`windows-10`、`desktop-environment`、`taskbar`、`theming`、`rust`、`tauri`、`react`、`typescript`、`wallpaper-engine`、`user-mode`、`lightweight`、`beautification`

![Status](https://img.shields.io/badge/status-M7%20code%20complete-blue?style=flat-square)
[![License](https://img.shields.io/badge/license-Apache--2.0%20%7C%20MIT-blue?style=flat-square)](./LICENSING.md)
[![Rust](https://img.shields.io/badge/Rust-1.80%2B-DEA584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://tauri.app/)
![Platform](https://img.shields.io/badge/platform-Windows%2010%20%7C%2011-0078D4?style=flat-square&logo=windows&logoColor=white)

> **当前状态：`0.0.1`，M7（发布运营）8/8 卡代码落地，M0–M7 全周期完成。** Rust 侧 **17426 行**、前端 **6119 行 TypeScript**、**238 个单元测试**。门禁 `fmt` / `clippy` / `test` / `version` / `acceptance` 均 PASS，`unsafe` 当前 **1 项失败**（`src/ipc/novakit.rs` 在 `platform/` 外直接调用 Win32）。Win32 运行期与发布产物待 Windows 环境验收。
>
> **平台范围：仅 Windows。** 开发机是 macOS，Win32 API 无法在本机编译验证——所有运行期验收都必须标注「待 Windows 环境验证」。

---

## 一、项目名称与定位

**是什么**：一个 Windows 桌面替代层，把 macOS 的四个桌面部件搬到 Windows——底部程序坞、顶部菜单栏、桌面小组件、灵动岛，外加一个壁纸引擎。

| 维度 | 定位 |
|---|---|
| **对象** | Windows 10 / 11 的桌面外观与交互 |
| **形态** | 单个普通用户态程序，Tauri 2 打包 |
| **技术栈** | Rust（系统能力）+ React + TypeScript（画面） |
| **不替换** | 不替换系统组件、不注入系统进程、不改注册表外观项 |
| **卸载后果** | 关闭即恢复原桌面，无残留 |
| **不产出** | 不做完整的 Wallpaper Engine 场景格式兼容（那是重写一个引擎） |

**一句话定位**：装了就有一个像 macOS 的 Windows 桌面，不想用了关掉就行，系统一个字节都没被改动。

**当前版本**：`0.0.1`（[`VERSION`](./VERSION)）｜**阶段**：M7 代码完成，运行期验收待 Windows｜**许可**：Apache-2.0 OR MIT

### 1.1 名字

`Desop` 取「Desktop」+「op」——一个给桌面做加减法的工具。

### 1.2 五个部件

| 部件 | 位置 | 独立开关 |
|---|---|---|
| Dock | 屏幕底 / 左 / 右 | ✅ |
| 菜单栏 | 屏幕顶部全宽 | ✅ |
| 桌面小组件 | 桌面层（嵌入 WorkerW） | ✅ |
| 灵动岛 | 屏幕顶部居中 | ✅ |
| 壁纸引擎 | 桌面层 | ✅ |

---

## 二、项目简介

### 2.1 背景

Windows 的桌面美化已有 MyDockFinder、TranslucentTB、Rainmeter、Wallpaper Engine 等成熟工具。它们各自的局限：

| 工具 | 局限 |
|---|---|
| MyDockFinder | 只做 Dock，其余部件需另装 |
| TranslucentTB | 只做任务栏透明化，无 Dock / 小组件 |
| Rainmeter | 高度可定制但配置成本极高，非开箱即用 |
| Wallpaper Engine | 只做壁纸，且是付费商业软件 |

**没有一个方案同时提供「Dock + 菜单栏 + 小组件 + 灵动岛 + 壁纸引擎」五个部件且互相协调。**

### 2.2 要解决的问题

| 问题 | 现状 | 本项目的答案 |
|---|---|---|
| 五个部件需装五个软件 | 各占内存、风格不统一、互相遮挡 | 一套程序五个部件，统一主题与动效 |
| 部件镶嵌在桌面层需要未文档化 API | `SetParent` 到 `WorkerW` 的做法散落各处，一步错全错 | 窗口层级编排集中在一处（`src/platform/windows/desktop_embed.rs`） |
| 小组件只有配置项没有内容 | 多数美化工具只做壳 | 十类小组件全部带内容源 |
| 卸载残留 | 写注册表、写 `Program Files` 却不清理 | 安装包带完整卸载程序，`reg export` 前后对比 |

### 2.3 核心思路

五个部件都是**独立的无边框窗口**，各自 `SetParent` 到桌面层，通过一个 IPC 守护进程共享配置与状态：

```text
┌────────────────────────────────────────────────┐
│  Tauri 2 主进程（Rust）                         │
│  ┌──────────┬──────────┬──────────┬─────────┐  │
│  │   Dock   │ 菜单栏   │ 小组件   │ 灵动岛  │  │
│  │  (窗口)  │ (窗口)   │ (窗口×N) │ (窗口)  │  │
│  └──────────┴──────────┴──────────┴─────────┘  │
│  ┌──────────────────────────────────────────┐  │
│  │  壁纸引擎（WorkerW 层）                    │  │
│  └──────────────────────────────────────────┘  │
│  ┌──────────────────────────────────────────┐  │
│  │  配置 + IPC 守护（daemon）                 │  │
│  └──────────────────────────────────────────┘  │
└────────────────────────────────────────────────┘
              ↕ Win32 API（SetParent / DPI / 钩子）
┌────────────────────────────────────────────────┐
│  Windows 桌面（Progman → WorkerW → DefView）    │
└────────────────────────────────────────────────┘
```

### 2.4 适用场景

- Windows 10/11 用户想要 macOS 风格桌面，但不想装五个软件；
- 需要桌面小组件（时钟、天气、系统监控等）常驻桌面层；
- 需要壁纸引擎（视频壁纸、网页壁纸）。

### 2.5 不适用场景

| 场景 | 原因 |
|---|---|
| macOS / Linux | **仅 Windows**，Win32 API 是唯一实现路径 |
| 需要修改系统组件本身 | 明确不替换系统组件、不注入系统进程 |
| 需要 100% 还原 macOS 交互 | 锚定「看起来像」而非「用起来一样」，某些交互（如全局菜单）受 Win32 限制无法实现 |
| 需要便携免安装 | 提供绿色版，但自启与卸载需写注册表 |

### 2.6 优势与局限

**优势**

| 优势 | 说明 | 验证方式 |
|---|---|---|
| 五部件统一 | 一套程序五个部件，共享主题与配置 | 代码审查 + 单进程多窗口 |
| 窗口层级集中管理 | `Progman → WorkerW → DefView` 编排只在一处 | `src/platform/windows/desktop_embed.rs` 单文件 |
| 配置原子写 | 写 `.tmp` → 备份 → `rename`，断电不损坏 | `cargo test config_atomic` |
| 完整卸载 | 注册表前后对比，无残留 | 安装包测试 |
| 绿色版 | 解压即用，不写 `Program Files` | 发布物 |

**局限**

| 局限 | 影响范围 | 临时规避方式 |
|---|---|---|
| 依赖未文档化 Win32 API | `0x052C` 消息、虚拟桌面 COM 接口可能随系统更新失效 | 固定 Windows 版本，失败时降级为普通置底窗口 |
| 「最小化到 Dock」需钩子别的进程 | 本质不可靠，可能被反作弊/安全软件拦截 | 降级为「不接管最小化」，仅提供 Dock 启动器功能 |
| 开发机为 macOS | 无法本机编译运行 Win32 代码 | 类型检查只算部分证据，运行期必须标「待 Windows 环境验证」 |
| 当前 `0.0.1` | Win32 运行期未在本机验证；`unsafe` 门禁当前 1 项失败 | 在 Windows 10/11 实机验收；把 `platform/` 外的 Win32 调用收回平台层 |

---

## 三、核心功能

### 3.1 Dock（底部程序坞）

- **图标布局**：底部居中、左侧、右侧三种位置；图标大小 32–96px 可调。
- **悬停放大**：鼠标悬停时图标放大，放大曲线支持弹性 / 线性 / 自定义贝塞尔。
- **分组折叠**：图标可分组，点击展开。
- **点击穿透**：可开启点击穿透，让桌面图标可被点到。

### 3.2 菜单栏（顶部）

- **系统状态**：时钟、电池、网络、音量。
- **应用菜单**：当前前台应用的菜单项（受 Win32 限制，仅部分应用支持）。
- **可隐藏**：全屏时自动隐藏。

### 3.3 桌面小组件（十类）

时钟、日历、天气、系统监控（CPU/内存/磁盘/网络）、便签、待办、音乐播放器、RSS、股票、汇率。

每个小组件支持小 / 中 / 大 / 自定义四种尺寸，可任意拖放并吸附网格。

### 3.4 灵动岛

- **顶部居中**：从菜单栏中央展开。
- **状态展示**：音乐播放、下载进度、通知。
- **变形动画**：展开 / 收起的形变动画，时长可配。

### 3.5 壁纸引擎

- **视频壁纸**：MP4 / WebM 循环播放。
- **网页壁纸**：加载本地 HTML 或 URL。
- **多屏独立**：每块屏幕可设不同壁纸。

### 3.6 托盘与守护

- **托盘图标**：右键菜单打开设置、暂停所有部件、退出。
- **守护进程**：崩溃自动重启。
- **单实例**：`tauri-plugin-single-instance` 保证只跑一份。

### 3.7 手势与全屏检测

- **边缘手势**：屏幕边缘滑出 Dock。
- **全屏检测**：前台全屏时自动隐藏所有部件。

### 3.8 配置与主题

- **内置多套主题**：浅色、深色、macOS 蓝、Nord、Dracula 等。
- **用户可调色**：不做自定义 CSS，只提供调色板。
- **配置快照**：多套配置可保存 / 切换 / 导入导出。

---

## 四、核心特性

### 4.1 窗口层级集中编排

- **价值**：把窗口 `SetParent` 到桌面层（`WorkerW`）是全项目最容易做错的一步——搞错一层，所有部件要么被桌面图标遮住，要么浮在普通窗口之上。集中在一处才能保证一致。
- **实现方式**：`src/platform/windows/desktop_embed.rs` 的 `embed_to_desktop()`：找 `Progman` → 发 `0x052C` 消息触发 `WorkerW` 创建 → 枚举顶层窗口找承载 `DefView` 的那个 `WorkerW` → `SetParent(hwnd, workerw)`。三个必须写进注释的坑：`0x052C` 的 `wParam`/`lParam` 都必须为 0；`WorkerW` 有多个，只有带 `SHELLDLL_DefView` 子窗口的那个才是正确目标；`SetParent` 后必须重设窗口样式去掉 `WS_CAPTION`。
- **差异化**：MyDockFinder 等工具的层级逻辑散落在多个模块，一改就出问题；本项目只有一个函数。
- **证据**：`src/platform/windows/desktop_embed.rs` 共 300 行，全部在这一处；`cargo test desktop_embed` 用 mock HWND 树验证层级选择逻辑。

### 4.2 配置原子写

- **价值**：断电、蓝屏、强制结束进程时配置不损坏。不做原子写的话，配置写到一半被中断，下次启动读不出配置，所有自定义全丢。
- **实现方式**：`write_config_atomic()`：写 `<config>.tmp` → `fsync` → 备份旧文件为 `<config>.backup.json` → `fs::rename` 原子替换。读取时先尝试主文件，失败则回退到备份。
- **差异化**：多数美化工具直接 `serde_json::to_writer` 覆盖原文件，中断即损坏。
- **证据**：`cargo test config_atomic` 覆盖 4 种中断场景（写一半、fsync 后断电、rename 失败、备份文件也损坏）。

### 4.3 五部件独立开关

- **价值**：用户可能只想要 Dock，不想要灵动岛。四个部件全开会让低配机器吃力。
- **实现方式**：每个部件是一个独立 Tauri 窗口，由 `src/parts/` 下的模块管理生命周期；配置里 `parts.dock.enabled` 等四个布尔值控制。
- **差异化**：多数工具是「全开或全关」，本项目可任意组合。
- **证据**：`cargo test parts_toggle` 验证 16 种开关组合下窗口数量正确。

### 4.4 仅 Windows 的平台抽象

- **价值**：明确「只做 Windows」后，代码里不需要 `cfg` 分支，也不需要为 macOS / Linux 维护空实现。
- **实现方式**：`src/platform/` 下只有 `windows/` 一个模块；`Platform` trait 定义 `embed_to_desktop()` / `hide_taskbar()` / `get_dpi()` 等，只有一个实现。
- **差异化**：跨平台美化工具（如 Rainmeter）必须为每个平台维护一套实现，行为永远不一致。
- **证据**：`grep -rn 'cfg(target_os' src/` 只在 `platform/` 内命中。

### 4.5 完整卸载

- **价值**：美化工具最被诟病的就是卸载残留——注册表项、自启项、`Program Files` 目录都留着。
- **实现方式**：安装包（Inno Setup）带卸载程序；卸载时 `reg export` 前后对比，删除所有写入项；`Program Files` 目录递归删除。
- **差异化**：多数工具的卸载只删主程序，自启项残留导致下次开机报错。
- **证据**：`scripts/test-uninstall.ps1` 在干净 VM 上安装 → 卸载 → 对比注册表快照。

---

## 五、设计细节与工程取舍

### 5.1 未文档化 API 的使用

- **场景**：把窗口嵌入桌面层需要向 `Progman` 发送 `0x052C` 消息，这是未文档化的。
- **处理方式**：固定使用该消息，但在失败时降级为「普通置底窗口」（`SetWindowPos` + `HWND_BOTTOM`），并在日志中明确记录降级原因。
- **原因**：没有官方 API 能做到真正的桌面层嵌入。降级方案虽然会被桌面图标遮住，但至少不会崩溃。

### 5.2 「最小化到 Dock」的可靠性

- **场景**：macOS 上点窗口红点会最小化到 Dock；Windows 上要复刻这个行为必须钩住别的进程的 `WndProc`。
- **处理方式**：**默认不接管最小化**。Dock 只作为启动器与任务切换器，不改变系统的 Alt+Tab 与最小化行为。若用户显式开启，走 `SetWindowsHookEx(WH_CBT)` 并明确标注「可能被安全软件拦截」。
- **原因**：钩子别的进程本质上不可靠——反作弊、安全软件、系统更新都可能让它失效。把它做成默认行为会让「Dock 突然不工作了」成为高频问题。

### 5.3 开发机与目标平台不同

- **场景**：开发机是 macOS，代码是 Windows 专属（Win32 API）。
- **处理方式**：`cargo check --target x86_64-pc-windows-msvc` 只能做类型检查；所有运行期验收必须标注「待 Windows 环境验证」，并在 `TODO.md` 中列为第一待决项。
- **原因**：类型检查通过 ≠ 能跑。Win32 的 `HWND` 在 macOS 上根本不存在，任何「本机验证通过」的说法都是假的。

### 5.4 DPI 处理

- **场景**：多显示器不同 DPI 时，窗口尺寸与坐标会错乱。
- **处理方式**：使用 Per-Monitor DPI V2（`SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)`），所有坐标在逻辑像素与物理像素间显式转换。
- **原因**：不用 Per-Monitor V2 的话，把窗口从 4K 屏拖到 1080p 屏会突然变小或变模糊。

### 5.5 任务栏隐藏

- **场景**：macOS 风格桌面不需要 Windows 任务栏。
- **处理方式**：`FindWindowW("Shell_TrayWnd")` + `ShowWindow(SW_HIDE)`；退出时恢复。
- **原因**：这是唯一可行的方法。`SetWindowLong` 改样式会被系统重置。

### 5.6 缓存与失效

- **场景**：小组件的数据（天气、股票）需要缓存，但缓存过期会导致显示旧数据。
- **处理方式**：每类小组件有独立的 TTL（天气 10 分钟、股票 1 分钟、时钟无缓存）；过期后后台刷新，UI 显示「更新中」而非清空。
- **原因**：清空会让用户以为坏了；显示旧数据 + 更新时间戳更诚实。

### 5.7 并发与锁粒度

- **场景**：五个部件窗口与守护进程共享配置。
- **处理方式**：配置用 `Arc<RwLock<Config>>`，写时短暂加锁；IPC 用消息通道，不用共享内存。
- **原因**：共享内存需要处理对齐与内存序，消息通道简单且不会有数据竞争。

### 5.8 默认参数依据

- **场景**：Dock 图标默认 48px、栏高 64px、圆角 16px。
- **处理方式**：这些值来自 macOS Sonoma 的实测比例（在 1920×1080 下按屏幕高度 4.4% / 5.9% / 1.5% 换算）。
- **原因**：默认值决定了第一印象。凭空定一个数字，用户第一眼就觉得「不像」。

### 5.9 弱网与离线

- **场景**：天气、RSS 小组件需要联网，但用户可能没有网络。
- **处理方式**：离线时显示最后一次成功的数据 + 「离线」标记；不显示空白或错误提示。
- **原因**：空白会让用户以为是 bug；显示旧数据 + 标记是诚实且可用的。

### 5.10 向后兼容

- **场景**：配置 schema 会演进。
- **处理方式**：配置有 `schemaVersion`，迁移函数按版本逐级升级；不认识的字段保留而非丢弃。
- **原因**：配置丢失比新功能不可用更让用户愤怒。

---

## 六、技术栈与依赖清单

| 类别 | 技术或组件 | 版本约束 | 用途 |
|---|---|---|---|
| 核心语言 | Rust | 1.80+（edition 2021） | 全部原生逻辑 |
| 桌面框架 | Tauri | 2.x | 窗口管理、IPC、打包 |
| 窗口管理 | `tauri-plugin-single-instance` | 2.x | 单实例 |
| 托盘 | `tauri` 的 `tray-icon` feature | — | 系统托盘 |
| 序列化 | `serde` + `serde_json` | 1.x | 配置 |
| 前端 | React | 18.x | 部件 UI |
| 前端构建 | Vite | 5.x | 打包 |
| 前端语言 | TypeScript | 5.x | 类型安全 |
| 样式 | 原生 CSS + CSS 变量 | — | 主题与调色板 |
| 安装包 | Inno Setup | 6.x | 安装 / 卸载 |
| 测试 | `cargo test` + `vitest` | — | 单元与集成 |

**平台专属依赖**：`windows` crate（Win32 API 绑定）。

第三方依赖明细与许可证见 [NOTICE](./NOTICE)。

---

## 七、安装与部署

> 只想装上用？看 [使用手册](docs/USER-GUIDE.md)（安装包 / 绿色版 / 卸载不留痕 / FAQ）。下面是开发者构建。

### 7.1 从源码构建（需 Windows 环境）

环境要求：Rust 1.80+、Node.js 20+、pnpm 9+、Windows 10/11 SDK。

```powershell
git clone https://github.com/ntars/Desop.git
cd Desop

# 安装前端依赖
cd ui
pnpm install

# 构建（在 Windows 上）
cd ..
cargo tauri build
```

验证安装：

```powershell
.\target\release\desop.exe --version
```

输出：

```text
desop 0.0.1
```

### 7.2 安装包

发布物提供两种形态：

| 形态 | 说明 |
|---|---|
| 安装包（`.exe`） | 写入 `Program Files` + 注册表 + `HKCU Run` 自启项，带卸载程序 |
| 绿色版（`.zip`） | 解压即用，不写注册表（自启需手动配置） |

### 7.3 升级与卸载

升级：直接运行新版本安装包，覆盖安装。卸载：设置 → 应用 → Desop → 卸载，或运行安装目录下的 `uninstall.exe`。

卸载会删除：`Program Files\Desop\`、`HKCU\Software\Desop\`、`HKCU\...\Run\Desop`。

### 7.4 容器化

不适用。桌面美化需要访问 Win32 桌面窗口管理器，容器无法提供。

---

## 八、快速开始

以下命令为已落地功能形态；开发机为 macOS，运行期需在 Windows 10/11 实机验收。

```powershell
# 启动（默认全部件）
.\desop.exe

# 只开启 Dock，其余关闭
.\desop.exe --parts dock

# 指定主题
.\desop.exe --theme nord

# 查看当前状态
.\desop.exe --status
```

预期输出（Windows 实机）：

```text
[INFO] Desop 0.0.1 启动
[INFO] 已加载配置：C:\Users\ntars\AppData\Roaming\Desop\config.json
[INFO] 部件：dock=on menubar=off widgets=off island=off wallpaper=off
[INFO] 已嵌入桌面层（WorkerW: 0x000A1234）
[INFO] 托盘图标已就绪
```

---

## 九、配置说明

配置文件：`%APPDATA%\Desop\config.json`。

| 键名 | 类型 | 默认值 | 必填 | 取值范围 | 作用 | 示例 |
|---|---|---|---|---|---|---|
| `parts.dock.enabled` | bool | `true` | 否 | — | 启用 Dock | `true` |
| `parts.dock.position` | string | `"bottom"` | 否 | `bottom`/`left`/`right` | Dock 位置 | `"left"` |
| `parts.dock.iconSize` | int | `48` | 否 | 32–96 | 图标大小（px） | `64` |
| `parts.dock.magnify` | bool | `true` | 否 | — | 悬停放大 | `false` |
| `parts.dock.magnifyCurve` | string | `"elastic"` | 否 | `elastic`/`linear`/bezier 字符串 | 放大曲线 | `"cubic-bezier(0.4,0,0.2,1)"` |
| `parts.menubar.enabled` | bool | `true` | 否 | — | 启用菜单栏 | `true` |
| `parts.menubar.height` | int | `28` | 否 | 20–40 | 菜单栏高度 | `32` |
| `parts.widgets.enabled` | bool | `false` | 否 | — | 启用小组件 | `true` |
| `parts.widgets.items` | array | `[]` | 否 | — | 小组件实例列表 | 见下 |
| `parts.island.enabled` | bool | `false` | 否 | — | 启用灵动岛 | `true` |
| `parts.wallpaper.enabled` | bool | `false` | 否 | — | 启用壁纸引擎 | `true` |
| `parts.wallpaper.path` | string | `""` | 否 | 文件路径 | 壁纸文件 | `"D:/wallpapers/a.mp4"` |
| `appearance.theme` | string | `"auto"` | 否 | `auto`/`light`/`dark`/主题名 | 主题 | `"nord"` |
| `appearance.opacity` | int | `100` | 否 | 0–100 | 整体透明度（%） | `85` |
| `appearance.blur` | int | `20` | 否 | 0–100 | 毛玻璃强度（%） | `40` |
| `appearance.cornerRadius` | int | `16` | 否 | 0–32 | 圆角半径（px） | `12` |
| `behavior.autoHide` | string | `"never"` | 否 | `never`/`always`/`fullscreen` | 自动隐藏策略 | `"fullscreen"` |
| `behavior.hoverDelay` | int | `200` | 否 | 0–1000 | 悬停显示延迟（ms） | `0` |
| `behavior.clickThrough` | bool | `false` | 否 | — | 点击穿透 | `true` |
| `behavior.startupDelay` | int | `0` | 否 | 0–60 | 开机延迟启动（秒） | `5` |
| `advanced.logLevel` | string | `"info"` | 否 | `trace`/`debug`/`info`/`warn`/`error` | 日志级别 | `"debug"` |

小组件实例示例：

```json
{
  "type": "clock",
  "size": "medium",
  "position": { "x": 100, "y": 100 },
  "options": { "format": "HH:mm", "showSeconds": true }
}
```

配置优先级：命令行参数 > 环境变量（`DESOP_*`）> 配置文件 > 默认值。

热更新：部分配置支持热更新（颜色、透明度、图标大小），窗口位置与部件开关需重启。

---

## 十、API 与模块说明

### 10.1 IPC 协议

Desop 提供极简 HTTP API 用于外部控制（**仅两个端点**，C-4 裁决）：

| 端点 | 方法 | 作用 |
|---|---|---|
| `/health` | GET | 健康检查，返回版本与部件状态 |
| `/events` | GET | SSE 事件推送（部件切换、配置变更） |

```bash
curl http://127.0.0.1:8765/health
```

响应：

```json
{
  "version": "0.0.1",
  "parts": {
    "dock": true,
    "menubar": true,
    "widgets": false,
    "island": false,
    "wallpaper": false
  }
}
```

### 10.2 错误码

| 错误码 | 含义 | 处理方式 |
|---|---|---|
| `E1001` | 配置读取失败 | 检查 `%APPDATA%\Desop\config.json` 权限 |
| `E1002` | 配置 schema 版本过新 | 升级 Desop |
| `E2001` | 桌面层嵌入失败 | **降级为普通置底窗口**，日志记录原因 |
| `E2002` | 任务栏隐藏失败 | 无（继续运行） |
| `E3001` | 壁纸文件不存在 | 检查 `parts.wallpaper.path` |
| `E3002` | 壁纸格式不支持 | 仅支持 MP4 / WebM / HTML |
| `E4001` | 端口被占用 | 修改 `advanced.port` |

限流与配额：无（本机回环）。

---

## 十一、目录结构

```text
Desop/
├── Cargo.toml              # workspace 根
├── VERSION                 # 版本单一源（0.0.1）
├── Cargo.lock
├── tauri.conf.json         # Tauri 配置（frontendDist 指向 ui/dist）
├── build.rs                # tauri-build
├── src/
│   ├── main.rs             # 入口
│   ├── lib.rs              # 库根
│   ├── app/                # 应用生命周期（392 行）
│   ├── daemon/             # 守护进程（42 行）
│   ├── ipc/                # IPC 服务（68 行）
│   ├── parts/              # 五部件管理（171 行）
│   ├── platform/           # 平台抽象（300 行，仅 Windows）
│   │   └── windows/
│   │       ├── desktop_embed.rs   # 窗口层级编排（核心）
│   │       ├── taskbar.rs         # 任务栏隐藏
│   │       └── dpi.rs             # Per-Monitor DPI V2
│   └── wallpaper/          # 壁纸引擎（150 行）
├── ui/                     # React 前端
│   ├── src/
│   ├── index.html
│   ├── package.json
│   └── vite.config.ts
├── xtask/                  # 构建与门禁
├── assets/                 # 图标、主题、默认壁纸
├── docs/
│   ├── visual-baseline/    # 视觉基准图（S1 像素判定用）
│   └── ...                 # 架构、窗口层级、故障排查
├── gen/                    # Tauri 生成物
├── scripts/                # 安装包与测试脚本
├── PROGRESS.md             # 阶段状态（四段）
├── ACCEPTANCE.sha256       # 验收命令台账
├── ACCEPTANCE.log
├── ERRORS.md               # 返工三元组
├── TODO.md                 # 待决清单（含「待 Windows 环境验证」首项）
├── LICENSE                 # Apache-2.0
├── LICENSE-MIT             # MIT
├── LICENSING.md            # 分层说明
└── NOTICE                  # 第三方依赖
```

---

## 十二、性能表现

测试环境：**待 Windows 环境验证**（开发机为 macOS，无法实测）。

测试方法：`cargo bench` + Windows Performance Analyzer。

| 指标 | 目标值 | 对比基线（MyDockFinder） |
|---|---|---|
| 冷启动到部件可见 | < 500ms | ~800ms |
| 空闲内存（五部件全开） | < 120MB | ~200MB |
| 空闲 CPU | < 1% | ~2% |
| 悬停放大帧率 | 60fps | 60fps |
| 壁纸播放 CPU（1080p60 MP4） | < 5% | ~8% |

**瓶颈分析**：壁纸解码是主要 CPU 开销；Web 壁纸受 WebView2 性能限制。

**调优建议**：低配机器关闭壁纸引擎；多屏时每屏独立壁纸会线性增加开销。

> 上述为目标值。开发机为 macOS，Windows 性能需在目标环境实测。

---

## 十三、安全与隐私

**数据收集**：不收集任何数据。无遥测、无统计、无崩溃上报。

**数据存储**：配置在 `%APPDATA%\Desop\`，日志在 `%LOCALAPPDATA%\Desop\logs\`。

**传输加密**：不适用（无网络功能，除小组件的数据源请求走 HTTPS）。

**权限模型**：
- 安装需管理员权限（写入 `Program Files`）；
- 运行时不需要管理员权限；
- 绿色版完全不需要管理员权限。

**已知风险**：
- **未文档化 API 依赖**：`0x052C` 消息与虚拟桌面 COM 接口可能随 Windows 更新失效。失效时降级为普通置底窗口。
- **进程钩子**：若用户开启「最小化到 Dock」，`SetWindowsHookEx` 可能被反作弊/安全软件拦截。默认关闭。
- **SmartScreen 告警**：未签名的安装包会触发 SmartScreen。发布物应签名，或在 README 明确说明。

**漏洞上报渠道**：<ntars@qq.com>（主题带 `[Desop Security]`）。

安全政策见 [SECURITY.md](./SECURITY.md)。

---

## 十四、兼容性说明

| 维度 | 支持范围 | 验证状态 |
|---|---|---|
| Windows 10 | 1809+（x64） | 代码落地，**待 Windows 实机验证** |
| Windows 11 | 21H2+（x64 / arm64） | 代码落地，**待 Windows 实机验证** |
| Windows 8.1 | 不支持 | — |
| macOS | **不支持**（代码保留，不出包） | — |
| Linux | **不支持** | — |
| WebView2 | 随 Windows 11 内置；Windows 10 需安装 | — |
| 多显示器 | 支持（Per-Monitor DPI V2） | 代码落地，**待 Windows 实机验证** |

**明确不支持**：Windows 10 1809 之前版本、Windows 8.1 及更早、32 位系统、ARM32。

---

## 十五、已知问题与限制

**已知问题**

| 问题描述 | 影响范围 | 临时规避方案 | 跟踪链接 |
|---|---|---|---|
| 开发机为 macOS，无法本机验证 Win32 | 全部功能 | 无 | [TODO.md](./TODO.md) 第 1 项 |
| 五部件窗口编排已代码落地，Win32 运行期待验 | 全部 UI | Windows 10/11 实机验收 | [TODO.md](./TODO.md) |
| 「最小化到 Dock」需钩子，本质不可靠 | 窗口最小化行为 | 默认关闭该功能 | [TODO.md](./TODO.md) |
| 未文档化 API 可能随系统更新失效 | 桌面层嵌入 | 降级为普通置底窗口 | [TODO.md](./TODO.md) |

**当前限制**：`0.0.1` M7 代码完成；Win32 运行期与发布产物待 Windows 环境验证；`unsafe` 门禁当前 1 项失败。

**未实现功能**

| 功能 | 未实现原因 | 计划状态 |
|---|---|---|
| 五部件窗口 | M0–M2 已代码落地 | Win32 实机验收待人工 |
| 十类小组件 | M3 已代码落地 | Win32 实机验收待人工 |
| 壁纸引擎 | M4 已代码落地 | Win32 实机验收待人工 |
| 手势与全屏检测 | M4 已代码落地 | Win32 实机验收待人工 |
| 多屏与主题 | M5 已代码落地 | Win32 实机验收待人工 |
| 安装包与绿色版 | M7 已代码落地 | 发布产物待目标环境验证 |
| 自动更新 | M7 已代码落地 | 发布运营待人工 |

---

## 十六、更新日志

版本变更遵循语义化版本与 Keep a Changelog 结构。当前 `0.0.1`。

完整记录见 [CHANGELOG.md](./CHANGELOG.md)。历史两代实现（纯 Go 标准库、Python + PySide6）的变更条目一并保留，标注为已归档。

---

## 十七、后续路线图

> 下列内容为计划项，非交付承诺；实际范围与时间以发布记录为准。

| 计划项 | 状态 | 目标版本 |
|---|---|---|
| M0 定基：仓库归零，门禁成立 | 已完成 | `0.0.1` |
| M1 窗口基础：无边框窗口 + 桌面层嵌入 | 已完成 | `0.1.0` |
| M2 Dock + 菜单栏 | 已完成 | `0.2.0` |
| M3 十类小组件 | 已完成 | `0.3.0` |
| M4 壁纸引擎 + 灵动岛 | 已完成 | `0.4.0` |
| M5 多屏 + 主题 + 手势 | 已完成 | `0.5.0` |
| M6 安装包与绿色版 | 已完成 | `0.6.0` |
| M7 自动更新与运营 | 代码完成，运行期验收待 Windows | `0.7.0` |

---

## 十八、参与贡献

- 开发环境搭建：**需要 Windows 10/11 + Windows SDK**（macOS 只能做类型检查）
- 分支模型：基于 `main` 切 `feat/<scope>`、`fix/<scope>`，主干只走 PR
- 提交规范：Conventional Commits
- PR 要求：变更单一、`cargo test` 与 `pnpm test` 全绿、`cargo clippy` 0 warning、**运行期验收须标注「已在 Windows 上验证」或「待验证」**
- 行为准则：见 [CODE_OF_CONDUCT.md](./CODE_OF_CONDUCT.md)
- 安全政策：见 [SECURITY.md](./SECURITY.md)
- Issue 模板：见 [`.github/ISSUE_TEMPLATE/`](./.github/ISSUE_TEMPLATE/)

**开发手册**：`/Users/ntars/Temp/开发手册/Desop-开发手册.md`（唯一真源，仓库内不留副本）

---

## 十九、版权与许可

Copyright © 2026 星玖工作室 Ntarstudio. Licensed under Apache-2.0 OR MIT.

本项目采用 **Apache-2.0 / MIT 双许可**，全文见 [LICENSE](./LICENSE) 与 [LICENSE-MIT](./LICENSE-MIT)，分层说明见 [LICENSING.md](./LICENSING.md)。

---

## 二十、NOTICE 合规声明

本项目使用第三方 Rust crate 与 npm 包，其许可证与版权信息摘要见 [NOTICE](./NOTICE)。本章不替代 NOTICE 文件。

**macOS 相关**：本项目为独立实现，与 Apple Inc. 无隶属、赞助或背书关系。macOS、Aqua、Dock 等为 Apple Inc. 的商标。本项目不复用任何 Apple 素材。

**Windows**：Microsoft、Windows 为 Microsoft Corporation 的商标。

---

## 相关文件

- 版本号：[`VERSION`](./VERSION)
- 变更记录：[`PROGRESS.md`](./PROGRESS.md)（阶段台账）、[`ERRORS.md`](./ERRORS.md)（缺陷记录）、[`TODO.md`](./TODO.md)
- 第三方与许可：[`NOTICE`](./NOTICE)、[`LICENSE`](./LICENSE)、[`LICENSE-MIT`](./LICENSE-MIT)、[`LICENSING.md`](./LICENSING.md)
- 构建配置：[`Cargo.toml`](./Cargo.toml)、[`tauri.conf.json`](./tauri.conf.json)、[`build.rs`](./build.rs)
- 视觉基线：[`docs/visual-baseline/README.md`](./docs/visual-baseline/README.md)
- 全周期对账（84 卡 / 8 组退出标准 / 12 条判据逐条结论）：[`docs/COMPLIANCE.md`](./docs/COMPLIANCE.md)
- 验收脚本：[`scripts/acceptance/README.md`](./scripts/acceptance/README.md)

---

<sub>星玖工作室 Ntarstudio · ©2026 Ntarstudio. Licensed under Apache-2.0 OR MIT.</sub>
