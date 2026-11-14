# 95 fresh merger：合并冲突检测与呈现

## 集成身份与核验

- 起始 INT `c665fb5669e56d5ffc9e404f7a846e61784f7304`；正式来源 `ticket/95-merge-conflict-detection`／`de33f62aa349c8ee19ba16b552d3870ca5124057`，tree `fe7289e46aabef57cd30db5b81d33a57cad23636`。产品提交 `4cf4e8076afef86008ce00e624d22ddf5e1a08b9`。两侧起始干净。
- 先将当前 INT 合入来源，正常文档 hook 提交为 `34422e317d3a338024f864c9876b60dd5ac3459b`，tree `dbe640287b171666ca855806e28eeffd07830c42`；再正常快进 INT 到同一提交。无冲突、无产品修改，合并 tree 与预先 `merge-tree` 结果精确一致。
- 独立核验 1695 份来源原件、129 份回执的 387 份 plan/stdout/stderr 哈希、15 份变更产品与测试文件；没有不一致。`red-host` 的公开入口确实遗漏 operation，`red-view` 的状态头确实遗漏操作与数量，两份 RED 都是指定行为断言失败；编译错误、错误参数和历史无效尝试不计 RED。
- 17 个变更产品函数 CRAP 最大 9.0609，dryer 的 61 个既有候选不涉及变更函数。当前 50 项有效 K＝38 项精确匹配当前全部输入＋12 项透明 Box 布局修正后的明确复用。逐项核对 baseline、mutant、comparison、候选源码哈希、同一失败目标与时间顺序，不以 mutator 标签替代回执。
- 12 项复用仅涉及两个输入文件的精确两行替换；候选所在源码和测试均未变，公开 JSON 回归、协议生成字节一致性与 Clippy 均已重新通过。发生源码变化的两个 git_read 候选确已重跑。保留全部 75 个历史候选，不把复用或历史重测算作 50 项全新运行。

## 检查与适用性

INT 相对来源已同步的依赖 `17bed633b` 只增加 92 记账文档。来源同步后，正常完整 hook 的 382 项源码、测试、依赖、配置输入逐字匹配产品提交和当前两棵树；因此复用其完整 `pnpm check`：desktop 483、Gateway 48、fixtures 145，Rust 1190 passed／0 failed／26 既有 ignored。来源合并正常文档 hook 通过，没有重复无输入变化的来源产品检查。

INT 独立 target 在稳定 `34422e317` 上实际运行 `pnpm check:evidence`：Git 读取宿主 **27 passed／0 failed**，纯视图 **22 passed／0 failed**；188＋9 项输入前后相同且匹配当前源码，原始 stdout/stderr/plan 哈希一致。公开宿主覆盖真实 merge、rebase、cherry-pick、revert、二进制与删除／修改无标记冲突、rename 三种少见阶段、外部中止和完成、缺失 blob 失败，以及子目录／嵌套仓库过滤与 index 原字节不变；视图覆盖类型、独立 X、静态冲突组、零冲突但操作未结束、失败与清除刷新。

首次正常产品 hook 的 248 字节枚举 Clippy 失败，以及只改两行 Box 后的完整重试 PASS 均保留。未抑制 lint 或放宽测试。merger 未改产品、未引入新裁定，已有 CRAP、dryer 和变异结果继续适用。

## 关票范围与下游

六项自动验收成立，95 本地技术关闭，Resolution `completed（技术关闭，待用户接受）`；P2 场景 10 自动通过。98 前置满足，99 仍等待 96。父票 86 保持 open，只追加 Comments；41 与 p2.md 原字节不变。全体候选完成后的 Standards／Spec 双轴评审和最终完整检查仍由总流程承担。

保留 [实现交付的合并注意](README.md#合并与下游注意)：93 普通暂存排除 `comparison: null` 冲突组；Rust `Ready.changes` 是 `Box<GitChanges>`，`operation`／`conflicts` 为必填夹具字段；99 的继续门控必须重新读取整个 Repository，不能用当前 Workspace 子目录空冲突列表代表全仓库已解决。稳定检查 PASS 后已把 HEAD/tree 与这些指针发送给协调者、93、94，并释放 heavy 窗口。

未做原生 UI、真实模型／Provider、默认应用数据区、真实凭证／Keychain／TCC 或签名操作；未推送、未合 main、未写 GitHub。自动场景 10 不等于 P2 Git 整行通过或用户接受。

## 原件与回收

原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/95/`；merger 原件位于其 `merger/`。机器指针与哈希见 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)。来源 ignored 原件另保全 9530 份、249920946 bytes，包含度量、LCOV、原始 profile、覆盖二进制、生成 schema，以及语义候选的非缓存源码；487 条符号链接记录目标而不遍历。27 个候选目录的 `.git` 是来源 checkout 的链接，不是独立登记的 worktree；其 target／依赖／运行时缓存不作原始证据保存。

来源 tracked／untracked 为空、已被 INT 包含、`lsof` 无文件或 cwd 占用后，正常 `git worktree remove` 成功，未使用 force，分支保留在 `34422e317`。可用空间 77453762560 → 89735831552 bytes，实测增加 12282068992 bytes；并发构建与文件共享可能影响差值，不把候选目录的逻辑体积当作实际释放量。这是正常集成后回收，没有触发应急清理。

一次只读 inventory 尝试对候选目录使用 `git -C`，因其 `.git` 是链接而产生循环链接告警和相对目录的误导性状态；未将其视作独立仓库或产品失败，随后用不追随符号链接的目录扫描保全实际原件。没有修改或删除未保全的候选源码。

收尾 `pnpm docs:check` PASS，4 份受维护文档通过，交付归档按仓库规则 excluded；`git diff --check` PASS。86 的 Comments 前正文、41、p2.md 和 main 均保持原字节／原 HEAD，非 `.scratch` 产品零差异。正常文档 hook 提交收尾，不重复产品全量检查。
