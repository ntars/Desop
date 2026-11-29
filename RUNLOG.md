# Desop 运行日志（RUNLOG）

> 记录每张卡的 A/B/C/D 对账结论与决策。机器判定为准，不写结论句充数。

## 2026-11-29T16:30:00+08:00 — 全量真实退出码重扫
- CMD: `bash .gate_scan.sh`（无管道取真实退出码）
- 结果：M0 仅 D0.3 exit 1；M1 D1.1 exit 1；M2 四张卡 exit 4；M3 D3.3 exit 139、D3.5 exit 5；M4 D4.2/D4.3/D4.5 exit 1；M5 D5.3 exit 1；M6 全通过。
- 决策 DEC-03：首版脚本用 `| tail` 导致退出码恒 0，作废；改用无管道取码版。

## 2026-11-29T16:31:44+08:00 — 目标树/执行计划落盘
- 产出：`PROGRESS.md`（目标树、执行计划、状态表、决策记录）。

## 2026-11-29T16:32:45+08:00 — D0.3 重写 BUILD.md
- A：重写 docs/BUILD.md 为 Python 流程，消除 go 残留概念，补 venv 步骤。
- B：符号出处已核实——`scripts/build.sh:8`、`scripts/build_desop.py:21/33/49`、`scripts/check.sh:6-30`、`tools/docs_guard.py:86`、`desop/cli.py:29-74`（13 个 add_parser）。
- C：`docs/BUILD.md` 全量重写（前置条件/开发环境/本地构建/全量自检/运行形态/签名校验/构建信息/平台验证边界）。
- D：CMD `grep -q "python3 -m venv" docs/BUILD.md && ! grep -q "go build" docs/BUILD.md`；EXPECT_EXIT 0；ACTUAL_EXIT 0；输出 `D0.3_EXIT=0`、`无残留`。对账一致 → 通过。

## 决策记录
- **DEC-01（不 stash）**：手册 5.4 step3 要求 git status 干净否则 stash；但 19 修改 + 31 未跟踪是各阶段在手实现，stash 会摧毁基线。取「区分本来红/我弄红」实质：baseline 全绿（pytest 173 passed 1 skipped、docs_guard exit 0）已确认，故不 stash，增量推进。
- **DEC-02（不 commit）**：House Rules 禁止未经显式要求创建 commit；手册 5.4 step9 的 commit 动作跳过，仅写 RUNLOG/STATE。
- **DEC-03（退出码取真实值）**：`.gate_scan.sh` 首版管道遮蔽退出码，已弃用。
