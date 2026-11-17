# 94 fresh merger：提交历史

## 集成身份与独立核验

- 起始 INT `f3e68cd4dee9dd14fb33ec23bdef331a93e06769`，tree `f8f6c711626bfecd3def7066bc5128b22d8f4204`；正式来源 `ticket/94-commit-history`／`736224491ab13da046e3f0fdea3371e87e1caa63`，tree `396820b1bb5373778905043ee71bec18d4f2a014`。两侧起始干净，原产品提交 `0a73ba82fbe112fdc25fa2870fdeea0bdf68a38b`。
- 先把当前 INT 合入来源；唯一文本冲突是 SYNC 末尾并列追加，双方历史均保留。95 的 Box、operation、conflicts 所需夹具适配已随该票提供，94 独立历史请求和夹具不引用这些结构。产品自动组合保留两票模块与导出，没有手工产品修复或新增自主裁定。
- 正常来源合并提交 `76047883df11f1e7432bc6057b56d27dd305f655`，tree `44d1f3e06a0a0549072bd522c3f22ae82ed788df`；暂存 tree 与提交 tree 相同，再正常快进 INT。后续只做记账，不改变产品源码。
- 独立核验 1456 份来源原件、113 份 receipt 的 339 份 plan/stdout/stderr 哈希、13 份产品文件。9 组有效 RED 分别命中历史未实现、详情缺失、unborn 被误报失败、范围越界、列表／加载／旧请求失效／详情缺失与异常时间等实际行为；编译或类型失败不计 RED。原宿主 31／视图 45 GREEN 与六项自动验收均有实际回执。
- 43 项当前唯一变异以原比较计划重新运行 evidence compare，全部 KILLED（33 工具＋10 语义）；逐项核对候选源码、baseline／mutant 哈希及同一失败目标。原始重命名 SURVIVED、强化配置后的 KILLED、类型／编译失败全部保留。重比对不是重跑候选测试。

## 历史 INVALID 索引的交叉核验

原 `invalid-history.json` 17 条历史记录及原件不改判、不改写；当前只有 **16 条仍无 receipt**。run `1794638456517670000-34785` 在该索引被过早列为无回执，实际于 06:40:56–06:41:30 UTC 已有 TEST_FAILED 及有效 compare KILLED，正式 43 项最终汇总已包含它：`paged` 的 `> → >=` 被 `a_full_last_history_page_has_no_phantom_next_page` 的「恰好 50 条不应有续页」断言杀死。索引引用的 wrapper-failure 文件不存在。

最终 K 来源是 `/Users/nineofour/Durio-artifacts/p2-git-86/94/mutation-rust-runs/1794638456517670000-34785/{receipt,comparison-result}.json`，merger 也独立重比对通过。该项不作为第 44 个 K，不把旧 INVALID 标签当作最终回执。活跃 README 和本票 Delivery record 已按实际现状更正；[索引交叉结果](MERGER-ARTIFACTS.json)指向 `merger/invalid-index-crosscheck.json`。

## 检查与适用范围

来源正常 `.githooks/pre-commit` 完整 `pnpm check` PASS：协议、格式、文档、TypeScript、Clippy 和全部测试通过；Rust **1198 passed／0 failed／26 既有 ignored**，desktop **491**、Gateway **48**、scripts **145**。434 项非归档受控输入在检查前后、提交对象和 INT 逐字相同。

INT 在稳定 `76047883df11f1e7432bc6057b56d27dd305f655` 的独立 target 上实际回归 **35 宿主＋48 视图，全部 PASS／零忽略**；192＋96 项输入前后与当前相同、原始输出哈希一致。覆盖 94 的分页、首父／根提交、合并／游离／空仓库、恶意程序不执行、Workspace 范围和迟到读取，以及 95 的真实冲突与操作状态组合。

原 41 个变更函数的 CRAP 最大 7，逐项与原始工具 EDN 相符；合并后 **40 函数字节不变**。仅组合后的协议 `typescript` 函数重新运行 llvm-cov／crapper／dryer，覆盖率 **100%**、CRAP **3**、无 ≥0.8 重复。新类型导出未新增业务条件或变异点；原 43 项 K 的候选源码与历史测试保持适用，按上述绑定复用，并非声称在整个新 INT 上重跑全部变异。正常 hook 与 INT 聚焦补足真实组合变化。

## 技术关闭、下游与限制

94 六项自动验收与关闭条件成立，State closed，Resolution `completed（技术关闭，待用户接受）`。主题 README／SYNC／任务图同步。P2 场景 13 增加只读历史切片证据，但 durio 标记和 Run／ToolCall 跳转仍待 100；100 的 92／94 已满足，仍等 96。父票 86 保持 open，只追加 Comments；41 与 p2.md 原字节不变。全体候选固定后的 Standards／Spec 双轴评审和最终完整检查仍由总流程承担。

07:50:09 UTC 稳定 PASS 后把产品 HEAD/tree 与恢复通知发给协调者及 93／98；heavy 已释放，未中断其候选。未做原生 UI、真实 Provider／模型、默认应用数据、真实凭证／Keychain／TCC 或签名操作；未推送、未合 main、未写 GitHub。

## 原件与正常回收

原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/94/`。回收前持久保全 3233 份 ignored 原件（152531419 bytes）、189 条符号链接目标清单，另存组合度量后的 7 份刷新副本（4793151 bytes），总计 **3240 份**；每份 SHA-256 复核。27 处可重建缓存不作为唯一证据，不遍历候选的 `.git` 符号链接。

来源 tracked/untracked 为空、已在 INT 中、lsof 无占用后正常 `git worktree remove` 成功，未 force，票分支保留 `76047883df11f1e7432bc6057b56d27dd305f655`。可用空间 83155771392 → 92653268992 bytes，实测增加 9497497600 bytes；差值可能含并发活动，属于常规回收，不是应急清理。[完整合并证据与哈希索引](MERGER-ARTIFACTS.json)。

收尾 `pnpm docs:check` 通过（4份受维护文档，交付归档按规则 excluded），`git diff --check` 通过；86正文、41、p2.md、main 与434产品输入保持原字节。正常文档 hook 提交，不重复产品全量。
