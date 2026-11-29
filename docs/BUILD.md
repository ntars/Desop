# 构建指南 / Build Guide

## 前置条件

- Python 3.10+ 或更新版本（推荐 3.10/3.11/3.12）。
- 目标运行时：Windows 10 / 11，用户态，不需管理员权限。
- 构建可在 macOS、Linux 或 Windows 上完成；产物为 Windows 可执行文件。
- 运行时依赖在打包时由 PyInstaller 一并纳入，最终用户无需另装 Python。

## 开发环境

首次开发/构建前，在项目根目录创建虚拟环境并安装依赖：

```bash
python3 -m venv .venv
.venv/bin/python -m pip install -U pip
.venv/bin/python -m pip install -e .
.venv/bin/python -m pip install pytest pytest-qt pytest-cov
.venv/bin/python -c "import PySide6, psutil, pytest; print('ok')"
```

虚拟环境固定为 `.venv`，不使用系统 Python，避免污染。重复执行本节是幂等的：venv 已存在时 `python3 -m venv` 只更新不重建。

## 本地构建

```bash
# macOS / Linux / Windows
./scripts/build.sh
```

`scripts/build.sh` 调用 `scripts/build_desop.py`：从 `VERSION` 读取版本号（`get_version()`），用 PyInstaller 打包 `desop/__main__.py`，产物写入 `release/desop-<version>/`。也可直接调用：

```bash
.venv/bin/python scripts/build_desop.py
```

输出目录：`release/desop-<version>/`，内含 `desop.exe`、`BUILD_INFO.txt`、`SHA256SUMS` 及随附文档；同时生成 `release/desop-<version>.zip`。

## 全量自检

```bash
# 纯逻辑测试
.venv/bin/python -m pytest tests/ -q

# 覆盖率门槛（layout/config/models ≥ 85%）
.venv/bin/python -m pytest tests/test_layout.py tests/test_config.py tests/test_models.py -q \
  --cov=desop.layout --cov=desop.config --cov=desop.models --cov-fail-under=85

# 文档技术栈/版本一致性守卫
.venv/bin/python tools/docs_guard.py

# 格式与静态检查（black / flake8 / mypy，已安装时执行）
./scripts/check.sh
```

自检命令的退出码是门禁：非 0 即视为构建未完成。

## 运行形态

```text
desop.exe start                 启动已启用组件
desop.exe run                   启动（start 的别名）
desop.exe stop                  停止当前实例
desop.exe status                查看状态和配置路径
desop.exe enable dock,widgets   启用组件并持久化
desop.exe disable island        禁用组件并持久化
desop.exe settings              打开图形设置
desop.exe selftest --seconds 10 自检并打印诊断
desop.exe api-event             查看灵动岛本地 API 示例
desop.exe doctor                诊断与信息收集
desop.exe reset-config          恢复默认配置
desop.exe package               打包分发
desop.exe update --check        检查更新（只提示，不静默安装）
```

托盘图标右键可开关组件、切换开机自启、退出。设置保存在 `%APPDATA%\Desop\config.json`。

## 签名与校验

每次构建会生成 `SHA256SUMS`：

```bash
# 校验制品完整性（在产物目录内）
cd release/desop-<version>
sha256sum -c SHA256SUMS
```

## 构建信息

`BUILD_INFO.txt` 记录：

- 版本号（读自 `VERSION`）
- 构建时间（UTC）
- Python 版本
- PyInstaller 版本
- Git commit hash

用于问题追踪与版本回溯。

## 平台验证边界

构建在本机完成，但产物运行于 Windows。以下项需在 Windows 10/11 实机按 `docs/ACCEPTANCE.md` 复验，本机不代为判定：

- GUI 渲染与交互（dock 放大、顶部栏、小组件、灵动岛动效）；
- 空闲 CPU < 1%、空闲内存 < 150 MB 的性能预算；
- 安装器、开机自启与卸载还原的完整性；
- 高 DPI（125%/150%/200%）与混合 DPI 多显示器场景。
