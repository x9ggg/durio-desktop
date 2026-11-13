# 87 第二次本地集成与技术关闭

2026-11-14，fresh merger `merge_87_retry` 只承担合并、验证、记账与回收。票 87 已本地 closed，Resolution 为 `completed（技术关闭，待用户接受）`；父票 86 保持 open。

## 来源与集成

- 起始 INT：`90fbb6129dcb0e6dd96b30e56ac45a15429e85db`。
- 来源分支：`ticket/87-git-environment-and-agent-convention`；完整交回 HEAD：`7e022bd321f8e954dfc07f979693bd3e0281378f`，tree `88c891803b986e967e935a350147b7e2a0689137`。
- 产品提交 `33a327e0c7e81867dbb5650167547dafcec47546`；诊断提交 `a1f22f1856626d5c86436396ede982218e5c4ffe` 仅在原来要求输出存在的断言中补完整 ToolCall 状态，没有改变判定、等待或并发度。
- 来源已在上次尝试合入当前 INT，本轮正常同步为 Already up to date。复用第二次实现者在这个组合上已通过的完整 hook；随后 INT 正常 fast-forward 到来源 HEAD，无冲突、无新增产品修改。正常快进不创建提交，也不触发 pre-commit；未绕过或修改 hook。
- 同步、快进与集成后检查均经 `heavy.sh`。检查在取得锁后核对可用空间 97,788,653,568 bytes，高于 4 GiB；INT 使用自己的 target 独立构建。实际使用的随包 Node 与来源树 SHA-256 相同，见 `runtime-audit.json`。

## 证据审计与检查

原件根：`/Users/nineofour/Durio-artifacts/p2-git-86/87/`。本轮原件位于其 `merger-retry-20261114/`，哈希入口为 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)。

- 第一轮清单 219 文件／99,730,475 bytes 与第二轮 163 文件／94,573,858 bytes 的 SHA-256 全部一致；66 份 receipt 的原始 plan／stdout／stderr 哈希全部一致。历史失败、无效 RED、COMPILE_ERROR、SOURCE_CHANGED 未改写。
- 三组有效 RED 分别实际观察到模型系统消息缺约定、Run／终端环境缺受控配置、不可读身份配置仍获准执行；首次字段误读的 prompt-red 不计 RED。Git 基线 8/8 GREEN；全部 208 个原基线输入中，只有此次测试诊断文件不同，产品及本票行为测试未变，因此原 RED／GREEN／度量／变异按这个范围复用。
- 原 23 个计入的变更函数 CRAP 均 <10，最高 9.1871；dryer 无 >=0.8 候选。工具实测 1 KILLED／2 SURVIVED，两个 force 站点在空 Config 的两个不同层只添加一次，无可移除 backend，按固定 libgit2 1.9.7 源码证明等价。11 个公开接缝行为比较均 KILLED。诊断函数 CRAP 1；mutator 实际调用后按内建规则跳过测试文件，不将跳过算作变异通过；受控拒绝只验证失败诊断可见。
- 最新正常提交 hook 完整 `pnpm check` PASS：Rust workspace 1137 passed／0 failed／26 ignored（宿主 1005／0／22），desktop 442、gateway 48、fixtures 145。完整检查的原始 JSON 在 stderr；365 项记录输入前后及当前来源树相同。外层 commit receipt 因 HEAD 改变而是 SOURCE_CHANGED，保持该分类；成功结论来自原始 hook JSON、exit 0、输入一致性与测试输出，不由 receipt 标签推断。
- 并入后 `integration-green/receipt.json` 在稳定 INT HEAD `7e022bd32` 为 **PASS，36/36，无 skip**，211 项输入前后相同。包括 Git 切片 8 项、jobs／services 并发组 27 项及既有真实 shell 入口 1 项；历史失败目标本次也通过。未为 SOURCE_CHANGED 重复已经适用的完整检查。
- 七项验收的逐项映射见 [实现交付](README.md#验收逐项)。场景 15 的实际请求已自动通过；场景 6 仅身份环境前提成立，面板提交的拒绝、输出、index 保留与操作记录仍待 96。本票不宣告整个 Git 操作面或 P2 通过。

## 历史失败与关票边界

第一次 merger 完整检查在 `revoking_the_approval_of_a_keep_retry_collects_its_job` 缺输出处失败，原件为 `merger-20261114/ticket-full/`。**这个单次失败仍未定因，不声称已经修复。** 之后完整宿主、有界 25 轮 jobs／services、最新完整 hook 及本轮集成检查未复现；这些通过样本不能证明历史原因消失。受控端口占用只用于验证新诊断，不是原故障的根因复现。

按 SESSION 的明确关票条件，逐项自动验收、有效 RED／GREEN、CRAP／变异、并入后检查均成立，因此本轮技术关闭，待用户接受；没有无限扩大未复现故障的重复，也没有以猜测修改产品。全局候选固定后的 Standards／Spec 双轴评审须保留并回看此限制，最终候选完整 `pnpm check` 仍由后续流程执行。

## 常规 worktree 回收

- 删除路径：`/Users/nineofour/Durio-desktop/.claude/worktrees/87-git-environment-and-agent-convention`；保留来源分支与 HEAD `7e022bd321f8e954dfc07f979693bd3e0281378f`。
- 当前树内 27 份 ignored 度量／覆盖率候选均已有逐字节一致的持久副本；此前第一轮 17 份遗漏 profraw 的补归档及第二轮原始 profile／profdata／仪器化二进制也保留。完整路径与哈希见 `ignored-preservation.json`、前轮清单及 `attempt-2/coverage-raw.json`，没有将原件留在待删树内。
- 删除前 tracked／untracked 状态为空，来源 HEAD 已为 INT 祖先，`lsof +D` 无打开文件或 cwd 占用；正常 `git worktree remove` 成功，未使用 force，分支回读仍为原 HEAD。
- 可用空间实测：95,809,810,432 → 103,422,394,368 bytes，增加 7,612,583,936 bytes。这是常规合入后回收，未触发低磁盘应急清理；并发活动可能影响差值。

## 记账与限制

更新 87 的 State／Resolution／Delivery record、主题 README、SYNC、交付任务图与 SCENARIOS；86 只追加 Comments，41 与 p2.md 不变。协调日志复制至 coordinator-ACTIONS，既有行动日志保留并追加本轮步骤。

沿用实现者关于账户配置来源、每次授权独立快照及 safe.directory 范围的自主裁定，没有新增产品裁定。只用临时数据区、合成账户与凭证、假上游；未运行真实 Provider／原生 UI／真实 Keychain、未启动默认数据区 App、未推送、未合 main、未写 GitHub。
