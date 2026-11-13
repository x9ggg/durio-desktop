# P2 Git 86 — 本轮执行授权与协调入口

日期：2026-11-14（Asia/Shanghai）。主仓库 `/Users/nineofour/Durio-desktop`。用户离线，不提问、不等待批准。

## 必读指针

- 仓库根 `AGENTS.md`；`docs/agents/{orchestration,testing,environment,issue-tracker,domain,research}.md`；`CODING_STANDARDS.md`、`GLOSSARY.md`、`docs/adr/`。
- `/Users/nineofour/.agents/skills/implement-spec/SKILL.md`、`/Users/nineofour/.codex/skills/ub-mode/SKILL.md`、实现者 `/Users/nineofour/.agents/skills/tdd/SKILL.md`。
- `.scratch/durio-macos-v1/issues/86-p2-git-operations.md`；分配的 87–100 子票；票 41、22 Answer；引用的 08、09、21、25；`docs/acceptance/stages/p2.md` Git 操作面十五场景。

## 用户执行约束

- 所有子 agent 新上下文，`gpt-6-astra`、`xhigh`，工具提供的 priority 服务档位（用户要求 fast）。只承担一个角色。
- 起点 main `02d829fcc949dd50e8da2da94be84eb95ce50741` 已核实，工作区干净；初始磁盘可用 83,670,624 KiB。
- 集成分支 `int/p2-git-86`，仅 merger 写入。票分支 `ticket/<NN>-<slug>`；票 worktree 在 `.claude/worktrees/<NN>-<slug>`，实现者仅写本人分支。不写 main。
- 同时最多三名实现者；Rust 构建/测试、pnpm check、产品提交、变异一律经 `scripts/agent-checks/heavy.sh` 共享锁。每次重型构建前检查可用 >=4 GiB；不足立即报告协调者，只有协调者可按用户规则清理。
- 每个行为变化先有效失败测试，再通过 `pnpm check:evidence` `phase: "red"` 保存预期失败后最小实现。编译失败、超时、零命中不算 RED。仅用规格三处接缝，断言使用者可见行为。
- 变更函数 CRAP <10；使用 crapper、dryer（消除 >=0.8 重复）、mutator。存活变异杀死或逐项证明等价；保留原始证据。禁止以手工替代工具未运行的事实。
- 行动及理由持续写每票交付目录日志。交回必须：已提交分支/HEAD、RED/GREEN 路径、CRAP 和变异结果、验收逐项证据；缺项退回本人补齐。
- 同一思路两次失败，先记录 Attack the Premise 再换思路。每票最多三位全新实现者；仍不足则搁置、保持 open，记录全部尝试/原始失败；依赖下游保持 open/阻塞。
- 不确定按 41/22 Answer → 引用 08/09/21/25 → 86 → 现有同类做法 → 最小可逆选择裁定，记该票 Comments「自主裁定」。需要未授权操作或改变产品范围时不做、不等，记录所需条件并报告。

## 已授权

创建分支/worktree、本地提交、本地合并进集成分支；票 21 选定 Git 读取库和传递依赖固定版本从 crates.io/npm 下载；缺运行时时 `pnpm sidecars:fetch`；更新 87–100、README 子票表、SYNC；符合关票条件后本地技术关闭。

## 禁止

推送、合 main、写 GitHub、开 PR；真实模型/真实 Provider；读取 `~/.config/durio-desktop/` env；真实 Keychain/证书/签名身份/TCC；启动读写默认应用数据区 App；原生 UI 验收；关闭或改写票 86、41 正文（86 只追加 Comments）；改 p2.md 场景或结果；降低/删除/绕过验收或已有测试。只用临时目录、合成凭证、假上游。

## Merger

票交回后先把当前集成分支合进票分支，解决冲突并跑受影响检查；再并入集成分支并验证受影响检查。产品提交经 heavy.sh。保留证据后删除已集成且干净/无占用的票 worktree，保留分支。有未提交/未跟踪内容不得删除。不得将 ignored 原始证据留在待删树中；先移到持久路径并更新记录。

关票仅当逐项验收自动证据、有效 RED/GREEN、CRAP/变异、并入后检查全部成立。State closed，Resolution `completed（技术关闭，待用户接受）`，Delivery record 写分支、提交、证据、P2 场景、限制/自主裁定；同步 README/SYNC。父票保持 open。

## 交付与最终检查

每票交付 `.scratch/durio-macos-v1/deliveries/86-p2-git/<NN>/`；原始大文件可置 `~/Durio-artifacts/` 并提交 hash/指针。集成报告 `.scratch/durio-macos-v1/deliveries/86-p2-git/README.md`，含候选提交/tree、14 状态/提交、15 场景结论/证据、最终 pnpm check 与 Standards/Spec code-review、可选建议、自主裁定、磁盘清理、剩余授权及行动日志。候选全部集成后固定，fresh code-review 双轴，修复已证实问题并复核，最终候选 heavy.sh 完整 pnpm check。所有剩余票搁置/被阻塞时可交付未完成报告，不冒称完成。

协调日志暂存在 `/tmp/durio-p2-git-86-coordination/ACTIONS.md`，由 merger 汇入交付目录。协调者不探索/修改产品代码。
