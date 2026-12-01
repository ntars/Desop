# 分层许可说明

> 本文件是人类可读的分层路由表。`LICENSE` 是 Apache-2.0 全文，`LICENSE-MIT` 是 MIT 全文。
> GitHub 只按 `LICENSE` 识别仓库主许可，因此显示为 Apache-2.0；MIT 覆盖的部分见下表。

本仓库按目录分层授权，只使用两种宽松许可证：**Apache License 2.0** 与 **MIT**。
许可全文见 [`LICENSE`](./LICENSE)（Apache-2.0）与 [`LICENSE-MIT`](./LICENSE-MIT)（MIT）。

Copyright © 2026 星玖工作室 Ntarstudio

---

## 零、默认归属（先看这条）

**下表未列出的、由本项目编写的文件，一律适用根 [`LICENSE`](./LICENSE)，即 Apache-2.0。**
唯一的例外是说明文档：`README.md` `README_EN.md` `LICENSING.md` `NOTICE` `CHANGELOG.md` 属文档层，
适用 [`LICENSE-MIT`](./LICENSE-MIT)（MIT）。

本仓库**已有实现代码**（Rust `src/` 12549 行 + TypeScript `ui/src/` 5025 行）。下表按真实目录路由。

## 一、分层映射

| 路径 | 许可 | 说明 |
|---|---|---|
| `src/` | **Apache-2.0** | 桌面层内核：窗口编排、五个部件、平台抽象、Win32 实装、IPC |
| `src/ipc/` | **Apache-2.0** | 供第三方程序推送状态的本地接口 |
| `ui/` | **MIT** | React + TypeScript 界面与渲染层 |
| `xtask/` | **MIT** | 构建与门禁任务 |
| `scripts/` | **MIT** | 构建、检查、安装与卸载脚本 |
| `build.rs` | **MIT** | 构建期胶水代码 |
| `docs/` `README.md` `README_EN.md` `LICENSING.md` `NOTICE` `CHANGELOG.md` | **MIT** | 说明文档 |
| `assets/` | **Apache-2.0 OR MIT** | 自制图标素材，随代码同许可 |
| 品牌名称、Logo、界面视觉设计 | **保留所有权利** | 不随代码许可授予 |

## 二、Apache-2.0 的两条额外义务

内核与本地接口选 Apache-2.0 而非纯 MIT，是因为它多给两样东西：

1. **明示专利授权**（第 3 条）：贡献者授予你使用其专利的许可。
2. **NOTICE 保留义务**（第 4 条 d 项）：再分发时须保留 [`NOTICE`](./NOTICE) 中的归属声明。

除此之外与 MIT 一样宽松：可商用、可闭源、可修改、可再许可，**没有传染性**。

## 三、关于「为什么不用 AGPL」

本项目最需要的是**插件生态**。灵动岛、Dock、小组件的价值取决于第三方愿意为它写插件。
AGPL 会直接杀死这一点：插件作者不愿让自己的插件被传染成 AGPL。

本地 IPC 接口也不构成「网络服务」——它跑在用户自己的机器上，不对公网提供服务。
AGPL 第 13 条在这里没有可约束的对象。

## 四、商标

「Desop」「星玖工作室」「Ntarstudio」等名称、Logo 与界面设计归星玖工作室所有。
代码许可只授予**代码**权利，不授予商标权。

「macOS」「Aqua」「Dock」「Windows」「Microsoft」「WebView2」等为各自所有者的商标，
本项目仅作描述性引用，与 Apple Inc.、Microsoft Corporation 均无隶属、赞助或背书关系。

## 五、第三方组件

详见 [`NOTICE`](./NOTICE)。

当前第三方依赖为 Rust crates（`tauri`、`serde`、`tokio`、`windows` 等）与 npm 包（`react`、`vite` 等），
**全部为 Apache-2.0 / MIT / BSD 系宽松许可**，与本项目的双许可兼容。运行时零 copyleft 依赖。

**禁止引入 copyleft 组件**（GPL / LGPL / AGPL / MPL）：宽松许可无法反向吸收 copyleft，
一旦引入，整个项目将被要求以该 copyleft 许可分发。新增依赖必须先登记到 `NOTICE`。
