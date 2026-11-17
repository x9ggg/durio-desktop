# 98 fresh merger：让 durio 解决合并冲突

## 集成身份与核验

- 起始 INT `12b200af3d0583c8f5f76491650fb92766ca4c88`（tree `f61ccfa86e8c09e8a5ed29625f959407291ac715`），干净；正式来源 `ticket/98-agent-assisted-conflict-resolution`／`15cefb658cb7f37eac3df79b25f55d7a3f481d66`（tree `ea4c9c4ae3a790dca4584f0b0bc250814047c10b`），产品提交 `ed1084fac30e50268ac98e79f2534e262f4ba6a0`。来源 tracked／untracked 干净。
- 先在票树把 INT 合入来源，合并提交 `2fe439f6aca2fcfcd65a078f7a6283f93a971855`，tree `f280f47dd247c7f95bbfe33a6b417a663219a8ba`，等于提交前暂存 tree；再把 `int/p2-git-86` 正常快进到同一提交。之后只追加交付与票据记账。
- 只读核验来源原件：RAW-MANIFEST 111 项中 110 项哈希一致。唯一差异是持久 `ACTIONS.md`：manifest 生成后又追加了一行 docs-only 提交记录；交付目录镜像与 manifest 一致，不是篡改。5 份 RED 回执都是 `TEST_FAILED`；30 行当前变异的 comparison 全部为 KILLED；18 个变更函数 CRAP 最高 6。七条验收的逐项绑定沿用 [acceptance-evidence.json](acceptance-evidence.json)。

## 冲突解决

- `GitChangesPanel.tsx`：同时保留 93 的 `Controls`（`panel`／`git`／`workspaceId`，行内暂存复选框与放弃按钮）和 98 的 `resolve` 预填回调；`ChangeGroup` 同时接收两组参数，`ResolutionButton` 保持不变。
- `ReviewPanel.tsx`：调用 `GitChangesPanel` 时，同时传入带「已填入」提示的 `resolve`，以及 `panel={gitPanel}`、`git`、`workspaceId`；93 的 `GitPanelBox` 与 94 的 `GitHistoryPanel` 保持 INT 原样。
- `App.tsx` 自动合并，已同时传入 `gitPanel` 与 `resolve`。`packages/protocol/src/index.ts` 经 heavy.sh 运行 `pnpm protocol:gen`，从 Rust 源重新生成，结果与自动合并逐字相同。没有手改生成文件。
- 合并没有引入新的产品裁定。`pnpm typecheck` PASS；prettier 对两份文件无改动。

## 度量与变异适用性

- 用 crapper 实测合并后的组合 TSX（`crapper-merged-tsx.txt`）：`ChangeGroup`、`ReviewPanel`、`Workbench` 的 CC 为 2，`GitChangesPanel`、`useNextTurn` 的 CC 为 1。按 0% 原生覆盖保守计算，CRAP ≤6，与来源实测值相同。
- 30 个变异位点位于 `turn_context.rs`、`turn_context/git_conflicts.rs`、`gitChangesView.ts`、`turnContextView.ts`。这些文件及对应测试在合并中没有改动，原有效 K 继续适用，因此没有在 INT 上重跑变异；组合后的依赖由下面的完整检查验证。dryer 结论没有新的输入变化，继续沿用。

## 两侧检查

- 合并前（票树暂存态，heavy.sh `check:evidence`）：视图 37/37 PASS（`gitConflictResolutionView`、`gitChangesView`、`turnContextView`、`gitPanelView`）；Rust `run_manager::tests::turns::`＋`turn_context::` 27/27 PASS，含全部 5 个 `conflict_resolution_*` E2E。原件在 `merger/pre-view/`、`merger/pre-rust/`。
- 合并提交的正常完整 hook：第 1 次 exit 1，提交未生成。唯一失败是 `durio-platform` 的 `the_login_shell_ignores_the_shell_variable`：`/usr/bin/dscl . -read /Users/nineofour UserShell` 返回 `eDSInvalidReference (-14071)`。该 crate 不在本次合并的改动范围内；随后单独运行该测试 3/3 通过，命令行 dscl 也正常，因此判为一次瞬时目录服务环境失败。用同一暂存 tree 原样重试，exit 0：Rust **1225 passed／0 failed／26 既有 ignored**，desktop **505**、Gateway **48**、fixtures **145** 全部通过，协议、格式、文档、类型与 Clippy 通过。两份日志都保留：`merger/merge-commit-hook-1-fail.log`（sha256 `82115cd5…`）、`merger/merge-commit-hook-2.log`（sha256 `db0ea3d4…`）。根因没有定位，不声称已修复。
- 并入后（INT `2fe439f6a`，独立 target，heavy.sh 完整 `pnpm check`）：exit 0，结果与上面相同，`conflict_resolution_*` 5 例与 3 个视图用例都在其中通过；日志 `merger/int-pnpm-check.log`（sha256 `e7f265c9…`）。INT 原有 ignored sidecars 只有 node、缺 codex，因此把票树已按固定字节物化的 sidecars 用 `cp -a` 复制过来（`diff -r` 一致）。没有改产品，也没有降低检查。

## 关票与场景

七条自动验收、有效 RED／GREEN、CRAP／dryer／变异、并入后检查全部成立，98 技术关闭：State closed，Resolution `completed（技术关闭，待用户接受）`。P2 场景 12 自动通过：实际请求含四项约定，产出进入待审阅，拒绝后恢复冲突标记。真实模型是否遵守约定不在门槛内。父票 86 保持 open，只追加 Comments；41 与 p2.md 未改。96、97 仍在实施，99、100 仍等待 96。Standards／Spec 双轴评审与最终候选的完整检查仍属总流程。未运行原生 UI、真实模型／Provider、默认应用数据或真实凭证／Keychain／TCC；未推送、未合 main、未写 GitHub。

## 原件保全与回收

持久根 `/Users/nineofour/Durio-artifacts/p2-git-86/98/`，本轮记录在其 `merger/` 下；机器索引见 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)，行动理由见 [MERGER-ACTIONS.md](MERGER-ACTIONS.md)。来源 ignored 原件另保全到 `merger/ignored-originals/`，共 **10694 份、269364198 bytes**，另有 **379 条符号链接**，逐项 SHA 与链接目标比对 0 不一致。范围包括变异候选副本（排除 target、node_modules、sidecars、`.git` 链接）、TS／Rust 覆盖率 profraw／profdata、覆盖二进制、`.metrics` 与生成 schema。构建缓存与依赖不作原件；sidecars 已有 `runtime-materialization.json` 的固定字节记录。

来源 tracked／untracked 为空、已被 INT 包含，lsof／进程检查也没有占用后，正常 `git worktree remove` 成功，没有使用 force；分支保留在 `2fe439f6a`。可用空间 `90465906688`→`105011896320` bytes，属于常规集成回收。
