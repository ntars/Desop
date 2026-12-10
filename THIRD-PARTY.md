# 第三方组件与商标声明

Desop — Windows 端桌面美化套装

Copyright © 2026 Ntarstudio（星玖工作室）

本文件按开源合规惯例，披露本项目使用的第三方组件、素材与算法来源。

## 一、当前实现形态

**Rust + Tauri 2 + React 的 Windows 用户态桌面替代层。**

| 项 | 状态 |
|---|---|
| 语言 | Rust（`src/` **12549 行**）+ TypeScript / React（`ui/src/` **5025 行**） |
| 运行时 | Tauri 2（WebView2 由 Windows 自带） |
| 平台 | 仅 Windows 10 / 11 |
| 单元测试 | **165 个** `#[test]` |
| 更新范围 | 不替换系统组件、不注入系统进程、不改注册表外观项 |

> **历史上的两代实现均已废弃**：最早的纯 Go 标准库版本归档于 `attic/go-2026-11/`（远端仓库），Python + PySide6 版本归档于 `/Users/ntars/Temp/ntars-refactor-20261130/manuals/`。本 THIRD-PARTY.md 只描述当前 Rust 实现。

## 二、第三方运行时依赖

### 2.1 Rust crates

全部依赖在 `Cargo.toml` 声明，通过 crates.io 获取，不 vendored 进仓库。

| Crate | 版本约束 | 许可证 | 用途 |
|---|---|---|---|
| `tauri` | `2` | Apache-2.0 OR MIT | 应用框架与 IPC |
| `tauri-build` | `2` | Apache-2.0 OR MIT | 构建期代码生成 |
| `tauri-plugin-single-instance` | `2` | Apache-2.0 OR MIT | 单实例锁 |
| `serde` / `serde_json` | `1` | Apache-2.0 OR MIT | 序列化 |
| `anyhow` / `thiserror` | `1` / `2` | Apache-2.0 OR MIT | 错误处理 |
| `tracing` / `tracing-subscriber` | `0.1` / `0.3` | MIT | 日志 |
| `tokio` | `1` | MIT | 异步运行时 |
| `parking_lot` | `0.12` | Apache-2.0 OR MIT | 锁 |
| `image` | `0.25.6` | Apache-2.0 OR MIT | 图标解码与缩放 |
| `base64` | `0.23.1` | Apache-2.0 OR MIT | 图标传输编码 |
| `sha2` | `0.10.9` | Apache-2.0 OR MIT | 完整性校验 |
| `zip` | `2` | MIT | 归档读写 |
| `windows` | `0.62` | Apache-2.0 OR MIT | Win32 API 绑定（仅 `cfg(windows)`） |

完整传递依赖树见 `Cargo.lock`。所有上述 crate 的许可证均为宽松许可（Apache-2.0 / MIT / BSD 系），与本项目的 MIT 许可兼容。

### 2.2 npm 包（仅前端构建）

| 包 | 版本约束 | 许可证 | 用途 |
|---|---|---|---|
| `@tauri-apps/api` | `^2.13.0` | Apache-2.0 OR MIT | 前端调用 Tauri IPC |
| `react` / `react-dom` | `^19.3.1` | MIT | UI 框架 |
| `typescript` | `^7.0.2` | Apache-2.0 | 类型检查（dev） |
| `vite` | `^8.4.0` | MIT | 构建（dev） |
| `@vitejs/plugin-react` | `^6.3.0` | MIT | Vite React 插件（dev） |
| `@types/react` / `@types/react-dom` | `^19.3.3` / `^19.3.0` | MIT | 类型声明（dev） |

全部为构建期或前端运行时依赖，随应用打包的只有编译后的产物；`node_modules` 不入库。

### 2.3 系统组件（不随本项目分发）

| 组件 | 提供方 | 说明 |
|---|---|---|
| WebView2 Runtime | Microsoft | Windows 10 1803+ 与 Windows 11 自带；Windows 10 早期版本由安装器引导安装 |
| Win32 API | Microsoft | 仅通过公开接口调用，详见下文 §四 |
| MSVC / Windows SDK | Microsoft | 编译期需要，不随程序分发 |

## 三、构建期工具链

| 工具 | 版本约束 | 是否随本项目分发 | 许可证 |
|---|---|---|---|
| Rust 工具链 | `stable >= 1.80` | 否 | Apache-2.0 OR MIT |
| Cargo | 随 Rust | 否 | Apache-2.0 OR MIT |
| Node.js + npm | 建议 `>=20` | 否 | MIT |
| MSVC 或 MinGW 链接器 | — | 否 | Microsoft EULA / 各自许可 |

上述工具均由使用者自行安装，不构成本项目的分发义务。

## 四、已声明但未使用其代码的参照对象

本项目在设计阶段参照了以下产品的**公开文档与用户可见行为**，**未复制任何源代码、二进制、图标、字体或界面素材**：

| 参照对象 | 参照内容 | 未使用 |
|---|---|---|
| macOS Aqua 桌面 | Dock / 菜单栏 / 灵动岛的交互范式 | 无任何 Apple 素材、图标、字体 |
| MyDockFinder | 功能范围对照 | 无代码、无素材 |
| TranslucentTB | 任务栏处理思路 | 无代码 |
| Rainmeter | 小组件配置模型的对比 | 无代码、无皮肤 |
| Wallpaper Engine | 壁纸引擎能力边界对照 | 无代码、不兼容其 `scene.pkg` 私有格式 |

`macOS`、`Aqua`、`Dock`、`Windows`、`Microsoft`、`WebView2` 等名称与商标归各自所有者。本项目与 Apple Inc.、Microsoft Corporation 均无隶属、赞助或背书关系。

## 五、素材来源

| 素材 | 来源 | 许可 |
|---|---|---|
| `assets/icons/icon.ico`、`icon.png`、`tray.png` | 本项目自制 | 随本项目 MIT |
| 界面图标 | 使用系统 API（`SHGetFileInfoW`）从用户机器上的实际程序提取，不内嵌任何图标库 | 归属各自应用 |
| 字体 | 使用系统默认 UI 字体，不内嵌字体文件 | 归属系统 |

**本项目不含任何第三方图标库、字体文件或图片素材。**

## 七、免责声明

本软件按「现状」提供，不附带任何明示或暗示的担保，包括但不限于适销性、特定用途适用性与非侵权担保。

**桌面替代类软件存在固有风险**：本项目通过公开 Win32 API 操作窗口层级、任务栏可见性与桌面层嵌入，在系统更新、第三方外壳替换、多显示器异构配置等场景下可能表现异常。使用者应在可回滚的环境中先验证，并自行承担使用风险。

作者与贡献者不对任何直接、间接、偶然、特殊或后果性损害承担责任，包括但不限于数据丢失、业务中断或设备损坏。

**本项目不修改系统文件、不写外观注册表项、不注入进程**，关闭程序即恢复原桌面；但这一设计不构成对任何具体环境下的行为保证。

## 八、修改声明

若你修改本项目的源代码并再分发：

1. 必须在修改处注明修改内容与日期；
2. 必须保留 [`LICENSE`](./LICENSE) 与本文件；
3. 不得暗示原作者为你的衍生作品背书；
4. 若引入新的第三方依赖，必须在本文件对应章节登记。
