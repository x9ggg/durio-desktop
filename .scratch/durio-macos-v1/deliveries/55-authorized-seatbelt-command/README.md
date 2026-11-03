# 票 55 交付材料：在授权范围内隔离执行命令

责任票：[55-authorized-seatbelt-command](../../issues/55-authorized-seatbelt-command.md)。本目录只放本票的证据与观察原件；结论与逐项验收见责任票的 Delivery record。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `pnpm check:evidence run` 的计划（RED／GREEN／手工变异），`manual_mutants.py` 与 `mutants-*.json` 是手工变异的驱动与变异表 |
| `checks/red-supervisor-boundary` → `green-supervisor-boundary` | 监督器 crate：监督器忽略授权、无 Seatbelt 时 6 项边界用例失败 → 实现后全部通过（含 seatbelt 单元用例） |
| `checks/red-supervisor-loopback`、`-2` | loopback／Unix socket 用例的两次重取：首轮 `nc` 一直连着，用例以等帧超时失败；`nc -z -U` 在无边界时也返回 1、不能区分；改用 `/usr/bin/perl` 客户端后取得有效 RED |
| `checks/red-host` → `green-host` | 宿主骨架（自检直接记为通过、不核对工具链、授权只含 Workspace、ToolCall 不记授权）下 9 项失败 → 实现后通过（GREEN 另含受影响的既有用例） |
| `checks/red-host-startup` → `green-host-startup` | `Host::start` 尚未调用自检时隔离状态停在 Pending → 实现后 Passed／Failed |
| `checks/red-ts` → `green-ts` | 前端：`isolationLine` 为返回 null 的桩、ToolCall 尚无「执行边界」一行时 3 项失败 → 通过 |
| `checks/manual-homebrew-in-boundary` | 手动执行的忽略用例：本机 Homebrew 工具链与 CLT git 在产品 profile 内实测（见下） |
| `checks/manual-mutants/` | 手工变异：基线、变异体运行与 `compare` 报告（`*-report.json`） |
| `checks/pre-commit-*.txt` | 各次提交 pre-commit（`pnpm check`）原始输出；`-invalid-fmt` 是格式未过的那次 |
| `checks/crapper-*.txt`、`dryer-*.txt`、`mutator-*.txt` | 质量工具原始输出（隔离副本上运行，见各文件首行）；`*-invalid-*` 为无效运行，原因见文件首行或责任票 |

原生窗口观察本次未做（GUI 锁被其他实施者持有），继续条件见责任票「未覆盖、人工／待授权缺口」。
