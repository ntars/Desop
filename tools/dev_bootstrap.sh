#!/usr/bin/env bash
# dev_bootstrap.sh — 幂等开发环境初始化脚本
# 重复运行安全：venv 已存在则复用，包已安装则跳过。
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VENV_DIR="$ROOT/.venv"

# 1. 创建 venv（已存在则跳过）
if [ ! -d "$VENV_DIR" ]; then
    echo "Creating virtualenv at $VENV_DIR ..."
    python3 -m venv "$VENV_DIR"
fi

# 2. 确定 Python 路径（兼容 macOS/Linux）
PYTHON="$VENV_DIR/bin/python"

# 3. 升级 pip
echo "Upgrading pip ..."
"$PYTHON" -m pip install -U pip > /dev/null 2>&1

# 4. 安装项目（editable）
echo "Installing project in editable mode ..."
"$PYTHON" -m pip install -e "$ROOT" > /dev/null 2>&1

# 5. 安装开发依赖
echo "Installing development dependencies ..."
"$PYTHON" -m pip install \
    pytest \
    pytest-qt \
    pytest-cov \
    black \
    flake8 \
    mypy \
    pyinstaller \
    > /dev/null 2>&1

# 6. 验证关键模块可导入
echo "Verifying key imports ..."
"$PYTHON" -c "import PySide6, psutil, pytest; print('OK')"

echo ""
echo "Development environment ready."
echo "  Python : $("$PYTHON" -V 2>&1)"
echo "  Venv   : $VENV_DIR"
echo ""
