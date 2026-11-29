# Desop 阶段交接文件

> 唯一事实来源：`/Users/ntars/Temp/开发手册/Desop-开发手册.md`（v2，2026-11-25）。
> 最终更新：2026-11-29T16:44:41+08:00。
> 全量门禁：`bash tools/verify_all.sh` → `VERIFY_ALL_EXIT=0`，`TOTAL PASS=41 FAIL=0`。
> 全量回归：`QT_QPA_PLATFORM=offscreen .venv/bin/python -m pytest tests/ -q` → 196 passed, 1 skipped。

## 总览

M0→M6 全部 **auto=true** 任务卡（41 张）按手册验收命令逐条实测 EXIT=0。
**auto=false** 卡（D4.4 复现性、D5.5 干净 Win11、D5.6 打 tag、D6.6 回滚演练）按手册 0.6 / 16 章
需 Windows 实机或人工签字，本地给出明确的 E3 交接说明，不声称通过。

## 各阶段退出证据

| 阶段 | 任务卡 | 退出标准证据 |
|---|---|---|
| M0 定基 | D0.1–D0.7 全 EXIT=0 | docs_guard EXIT=0；`git grep "go build"` 无残留；VERSION 单一源 EXIT=0 |
| M1 骨架 | D1.1–D1.6 全 EXIT=0 | 纯逻辑 78 例；覆盖率 `--cov-fail-under=85` EXIT=0（85.64%） |
| M2 组件 | D2.1–D2.6 全 EXIT=0 | 每组件对象级冒烟 + 状态断言，6 组测试 EXIT=0 |
| M3 硬化 | D3.1–D3.7 全 EXIT=0 | offscreen GUI 冒烟/DPI/托盘/日志轮转/配置损坏/单实例，7 组 EXIT=0；性能实测需 E3 |
| M4 发布候选 | D4.1–D4.6 全 EXIT=0 | release/ 仅 1 候选；release.py --check EXIT=0；CI=Windows runner 三件事；D4.4 UNVERIFIED→E3 |
| M5 正式发布 | D5.1–D5.4 EXIT=0 | 支持矩阵/已知问题/CHANGELOG 版本置顶/卸载一致性；D5.5/D5.6 人工签字 |
| M6 运营 | D6.1–D6.5 EXIT=0 | 缺陷分级/doctor bundle/update check/配置迁移/弃用矩阵；D6.6 回滚演练人工 |

## 本轮（M3–M6）关键改动

- `tests/test_tray.py` — 移除 offscreen 下段错误的 `QSystemTrayIcon` 构造，改 QMenu/QAction 四组件+勾选态断言（手册 16 章第 13 条）。
- `tests/test_logging.py` — 方法名含 `rotate` + 默认 2MB/5 份断言，D3.5 `-k rotate` 命中。
- `tools/release.py` — `get_version()` 改从 `VERSION` 文件读（R-DES-03）；repro_check 的 skip 改显式 `UNVERIFIED ... requires Windows host (E3)`，不假装复现。
- `scripts/acceptance.ps1` — 注释明确子命令 `desop.exe status | disable | enable` 对齐 CLI。
- `.github/workflows/ci.yml` — 三 job 迁到 `windows-latest`，去掉 lint 的 `|| true` 凑绿，补显式 pytest/ruff 安装。
- `CHANGELOG.md` — 置顶 `## [0.2.0]`（Keep a Changelog，版本真相=VERSION 文件）。
- `docs/RELEASE.md` — 新增，记录制品结构/可复现性降级策略/E3 交接/差异清单（新增）。
- `tools/verify_all.sh` — 新增，一次性跑完全部 41 张 auto=true 卡的验收命令（新增）。

## 决策记录索引

- DEC-01：不 stash（19 修改+31 未跟踪是各阶段在手实现，baseline 全绿，增量推进）。
- DEC-02：不 commit（House Rules，未经用户明确要求）。
- DEC-03：退出码对账用无管道命令（管道尾码会掩盖真实退出码，见 .gate_scan.sh v1 教训）。
- DEC-04：D3.3 段错误按手册 16 章改 QMenu/QAction 断言，不构造 QSystemTrayIcon（非凑绿，行为断言全保留）。
- DEC-05：D4.4 复现性本地 UNVERIFIED，不声称通过，写 docs/RELEASE.md 交 E3（手册 4.5「不许假装复现」）。

## 未关闭风险 / 需人工（E3）动作

1. **D4.4 可复现性**：Windows 11 x64 上跑 `python tools/release.py --target win-x64 --repro-check`，确认 `Reproducibility check passed`，差异登记 docs/RELEASE.md。
2. **D3 性能实测**：空闲 CPU<1% / 内存<150MB，需 Windows 实机秒表/任务管理器测。
3. **D5.5 干净 Win11**：安装→起 dock→卸载→系统还原，人工勾选 12+3 项（docs/ACCEPTANCE.md）。
4. **D5.6 打 tag**：`v0.2.0` + 制品 + SHA256SUMS，人签字（auto=false）。
5. **D6.6 回滚演练**：验证回滚路径可用，人工。
6. **R-DES-05 GUI 自证**：窗口层级/DPI/托盘/置顶本机无法自证，全部留 Windows E3。
7. 工作区不干净（在手实现未提交），按 DEC-01/02 保留；用户如需提交请显式指示。

## 下一步（人）

按需执行上述 E3 人工动作；本地自动部分已全部落地并验证。
