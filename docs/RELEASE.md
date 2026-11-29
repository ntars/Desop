# 发布与可复现性（M4）

## 版本真相

版本号唯一来源是仓库根 `VERSION` 文件（R-DES-03）。`tools/release.py::get_version()` 从该文件读取，
不再从 `desop/__init__.py` 解析 `VERSION =`（该文件只做转发：`__version__ = VERSION_FILE.read_text()`）。

## 制品结构（D4.3）

每次发布在 `release/desop-<version>/` 下产出：
- PyInstaller onedir 产物（`desop.exe` + `_internal/`）
- `BUILD_INFO.txt`：版本、target、commit、构建时间（含时间戳，允许每次不同）
- `SHA256SUMS`：除 `BUILD_INFO.txt` 外所有文件的 SHA256

`release/` 只保留最近一次 `desop-*` 候选，旧目录由 `cleanup_old_releases()` 移入 `attic/releases/`（D4.2）。

## 可复现性（D4.4，auto=false，需 Windows 宿主 E3）

**本地状态：UNVERIFIED。** macOS 宿主无法完成 PyInstaller 二次构建对比（editable install 下
`importlib.metadata.version("desop-macos")` 取不到版本，二次构建失败）。`tools/release.py --repro-check`
在本地显式输出 `UNVERIFIED: ... requires Windows host (E3)`，**不声称复现通过**——遵守手册 4.5
「不许假装复现」。

**允许的降级**（手册 4.5）：除 `BUILD_INFO.txt`（含时间戳）外，同 commit 两次构建逐文件 SHA256 一致。
差异项（若有）须登记到本文件下方「差异清单」。

**需人工（E3）在 Windows 11 x64 上执行**：
1. `python tools/release.py --target win-x64 --repro-check`
2. 确认输出 `Reproducibility check passed (excluding BUILD_INFO.txt)`
3. 若出现 `MISMATCH`，逐项登记到下方差异清单并说明来源（时间戳/路径/嵌入 commit）

## 差异清单

（暂无。Windows E3 验证后填写。）

## 发布 tag（D5.6，人签字）

`v<VERSION>`，附制品与 `SHA256SUMS`。当前 VERSION=0.2.0，是否打 tag 由人决定（auto=false）。
