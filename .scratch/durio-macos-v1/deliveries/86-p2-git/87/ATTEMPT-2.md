# 87 第二次尝试：保留失败原因与检查适用性

日期：2026-11-14。分支 `ticket/87-git-environment-and-agent-convention`，接管 HEAD `2d5bbe817bebdf98020ebd767ce2d59c98c6d520`，已经包含 INT `90fbb6129dcb0e6dd96b30e56ac45a15429e85db`。

本轮提交 `a1f22f1856626d5c86436396ede982218e5c4ffe`（tree `6c2831b1bf390dcd7f1bb4ccddbd7f5c4a521d36`）只改测试夹具的失败诊断：`Asking::output` 仍要求输出存在，缺失时把完整 `ToolCallView` 加入 panic。原有判定、等待、并发度及所有断言均未放宽；没有产品行为变化，也没有新增永久测试。

**历史集成失败仍未定因。** merger 的完整检查中，`revoking_the_approval_of_a_keep_retry_collects_its_job` 在取输出时失败，但记录没有原始状态或调用栈；不能据此认定是端口冲突、监督器启动、Git 配置或其他原因。本轮未复现该失败，不声称已经修复。票 87 保持 open，交 merger 与最终双轴评审核对该限制。

## 检查与诊断证据

原始目录 `/Users/nineofour/Durio-artifacts/p2-git-86/87/attempt-2/`；逐文件索引见 [ATTEMPT-2-ARTIFACTS.sha256](ATTEMPT-2-ARTIFACTS.sha256)。历史失败原件仍在同级 `merger-20261114/ticket-full/`，未覆盖或改写。

| 记录 | 事实及适用范围 |
| --- | --- |
| `host-repro-01` | 首次命令误用本包不存在的 `--lib`，COMPILE_ERROR；不计有效 RED。 |
| `host-repro-02` | 诊断版完整宿主 1005 passed / 0 failed / 22 ignored，默认并发。计划为 red，未观察到预期失败，所以 CLI exit 1；receipt 的实际测试结论为 PASS。 |
| `concurrent-repro-01` 至 `25` | jobs＋services 并发组 25 轮，每轮 27/27 PASS，随后停止重复。证明这些有界样本通过，不能证明历史故障不存在或根因已解决。 |
| `diagnostic-coverage` | 原失败目标在最终诊断代码上仪器化 GREEN，覆盖率用于本轮函数度量。 |
| `diagnostic-probe` | 临时让无关 listener 占住原目标服务端口；同一真实 Run 入口仍严格失败，panic 保留 `NotStarted`、端口占用原因及 `start_command` 调用栈。随后逐字节恢复 `jobs.rs` 并 touch。此为受控诊断验证，不是历史失败的根因复现或新增产品 RED；注入差异与原始 TEST_FAILED 均保留。 |
| `product-commit` | 已授权提交的 hook 完整运行 `pnpm check`，原始 hook JSON 为 PASS、exit 0：Rust workspace 1137/0/26（宿主 1005/0/22），desktop 442、gateway 48、fixtures 145。 |

`product-commit/receipt.json` 的外层结论是 **SOURCE_CHANGED**，没有改写成 PASS：证据运行器会在 Git 身份改变时这样分类（`scripts/agent-checks/evidence.mjs:236`），而此次被记录的命令正是 `git commit`。它的 365 项源码输入前后哈希完全相同，唯一触发是 HEAD 从接管提交变为上述诊断提交。`commit-check-audit.json` 独立核对原始 hook JSON、退出码、全部输入及测试计数；完整检查通过的结论来自这些原始事实。没有为修饰记录器结论再重复已经通过的完整检查。

## 度量与旧证据复用

- `Asking::output`：crapper 实测 CC 1、行覆盖率 100%、CRAP 1；dryer 对本次修改文件未发现 ≥0.8 重复候选。
- mutator 已实际运行，按其内建规则跳过 `tests/` 路径。`mutator.txt` 保留 `Skipping test file` / `No source files to mutate`，不能当作变异通过或杀死记录。此次只有测试诊断文本变化，没有新产品变异站点；无输出拒绝路径由上述受控注入验证。
- 24 份原始 profile、profdata、LCOV 与仪器化测试二进制已复制到持久目录 `coverage-raw/`，清单及 hash 在 `coverage-raw.json`。
- `evidence-applicability.json` 对照第一轮 `mutation-baseline` 的全部 208 项输入，唯一差异是本次测试诊断文件。Git 环境／约定的产品实现与本票测试均未变化，因此原三组有效 RED、Git 切片 8/8 GREEN、23 函数 CRAP、mutator 1 K／2 等价存活及 11 个行为回放 K 按原范围复用；不冒称它们在新 HEAD 上重新执行。

## 交回边界

本轮只处理票 87 的未通过集成检查。未改其他票、共享状态表、父规格或 P2 场景结果；未做原生 UI、真实 Provider、真实凭证／Keychain、默认应用数据区操作；未推送、未合 main。merger 负责后续集成和关票；历史失败未定因与工具跳过测试路径两项事实必须保留。
