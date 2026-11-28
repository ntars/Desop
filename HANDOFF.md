# Desop 阶段交接文件

## M0 定基 — 已完成

### 完成的任务卡
- **D0.1** ✅ 决策 D-0001：Python 为唯一实现，Go 树归档不删除
  - 验证命令：`python3 -c "import json;d=json.load(open('docs/DECISIONS.json'));assert any(x['id']=='D-0001' for x in d['items'])"` → exit 0
- **D0.2** ✅ 归档 Go 树到 `attic/go-2026-11/`
  - 验证命令：`test -d attic/go-2026-11/cmd/desop && test ! -d internal` → exit 0
- **D0.6** ✅ 修正 `cli.py` 平台自述（"macOS desktop layer" → "macOS-style desktop layer for Windows"）
  - 验证命令：`! grep -q "macOS desktop layer" desop/cli.py` → exit 0
- **D0.7** ✅ `docs_guard.py` 验证通过
  - 验证命令：`python3 tools/docs_guard.py` → exit 0

### M0 退出标准
- ✅ `docs_guard.py` 退出 0
- ✅ `git grep "go build"` 无命中（排除 attic/）
- ✅ VERSION 是三处唯一来源（`pyproject.toml` dynamic、`__init__.py` 读取、`build_desop.py` 调用 `get_version()`）

### 变更文件清单
- `attic/go-2026-11/` — 新目录，含原 `cmd/` 和 `internal/` Go 源码（13 个文件）
- `desop/cli.py:21` — description 从 "macOS desktop layer" 改为 "macOS-style desktop layer for Windows"
- `docs/DECISIONS.json` — 新增 D-0001 记录（items 数组）

### 基线状态
- Python 包：9 个 `.py`，共 1458 行
- Go 测试：13 个 `*_test.go`（已归档至 attic）
- Python 测试：6 个文件，约 77 个断言函数
- 版本号：单一源 `VERSION` = 0.2.0

### 下一步命令
```bash
# M1 阶段：安装依赖并运行基线测试
python3 -m venv .venv && .venv/bin/python -m pip install -U pip -e '.[dev]'
.venv/bin/python -m pytest tests/ -q
```

### 风险与未验证项
- PySide6 和 pytest 在本机尚未安装（需 M1 D1.1 准备环境）
- GUI 相关代码无法在本机验证（需 Windows 实机 E3）
