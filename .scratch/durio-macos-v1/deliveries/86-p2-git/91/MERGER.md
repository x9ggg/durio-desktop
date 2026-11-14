# 91 fresh merger：捕获 Git 位置与恢复预检

## 集成身份

- 起始 INT：`f0696e74d83292097e12280f1af4e87cb527c7a9`，工作区干净。
- 来源分支：`ticket/91-batch-capture-head-and-restore-precheck`；完整交回 `9c1e579425a9176e0fe990fb399b4d6e0686c335`；产品提交 `932d5ff5b1be2d97990bf59ae9b25be612334aa4`。
- 持久原件：`/Users/nineofour/Durio-artifacts/p2-git-86/91/`；本轮记录在 `merger/`，提交的机器索引为 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)。

## 证据适用性

- 独立核验 672 份实现原件、65 份 receipts 的 195 份 plan/stdout/stderr 哈希、20 份最终源文件；全部一致。8 组 RED 确为目标行为的断言失败，编译失败、超时、零命中不计入。
- 22 个变更产品函数 CRAP 全部 <10，最大 8.0291；dryer 无涉及变更函数的 ≥0.8 候选。17 个当前有效 K（工具 10、补充 7）逐项核对候选源码、baseline/mutant 原件、比较结果及失败含义；历史 18 项与首轮 10 次无 receipt 的无效运行保留，不混入当前计数。
- `coverage-rust-final` 124 passed／1 原有 ignored、`coverage-ts-complete` 7 passed。Rust 覆盖之后唯一输入变化为旧 Verification 夹具显式列名的一行修复；原行为断言未变，随后精确 GREEN 与正常完整 hook 覆盖该修复，产品函数的度量与变异源字节仍相同。
- 正常产品提交的完整 `pnpm check` PASS：Rust 1162 passed／0 failed／26 ignored、desktop 462、Gateway 48、scripts 145；协议、格式、文档、类型与 Clippy 通过。产品提交后非 `.scratch` 零差异，配置与依赖也不变，因此复用该完整检查，不为收尾重跑全量。
- 首次完整 hook 的 `table code_checkpoint has 5 columns but 4 values were supplied` 失败原件与第二次 PASS 分开保留；原因为旧夹具无列名 INSERT，修复仅补原四列，未放宽任何断言。两次日志哈希均已核验。

## 验收边界与后续合并

六项自动验收映射见 [实现交付](README.md#自动验收)。P2 场景 9 只通过恢复切片：捕获位置保留、另一 HEAD/分支的预检说明、HEAD 差异单独不拒绝、文件版本冲突仍整批暂缓；缓冲重载与审阅刷新等待 97，整场景仍未完成。91 技术关闭不代表用户接受或 P2 Git 整体验收。

本次未新增产品裁定；保留原 Comments 与来源解释。没有原生 UI、真实 Provider/模型、远端 Git 或默认 App 数据区的运行。最终候选的 Standards/Spec 双轴评审及完整检查仍由后续流程完成；87 的历史未定因单次失败限制照旧保留。

后续 merger 必须保留 [实现交付的协调指针](README.md#merger-协调)：90 的 ReviewPanel/DiffView 接入要保留 91 的恢复流程与提示；92 的尾迁移、两列 DROP 及 91 旧 schema 夹具需按真实迁移顺序一致合并，不重排产品迁移以掩盖夹具问题。

## 两侧检查与正常回收

先通过 `heavy.sh` 把当前 INT 合入来源，结果为 Already up to date；来源稳定 HEAD 的宿主 125 passed／1 原有 ignored、前端 7 passed。再正常 `git merge --ff-only` 至 `9c1e579425a9176e0fe990fb399b4d6e0686c335`（tree `d962607b2bc36ac7163108b55c9bbb12cd4d3bfc`），INT 独立 target 编译后同范围 125 passed／1 原有 ignored、7 passed。177 个 Rust 输入与 4 个前端输入两侧相同、前后相同，所有原始产物哈希复核通过。取得两次锁时都再次检查可用空间 ≥4 GiB。

来源的 `.metrics`、LCOV、profraw/profdata、覆盖二进制与生成 schema 共 17 份、92,455,901 bytes 已复制到持久目录并逐字节核对；通用依赖与构建缓存不作为原始证据归档。清理前 tracked/untracked 状态为空、来源 HEAD 已在 INT 中、lsof 无打开文件或 cwd 占用。正常 `git worktree remove` 成功，未使用 force；来源分支及完整 HEAD 保留。

可用空间 86,729,703,424 → 94,807,408,640 bytes，差值 8,077,705,216 bytes（并发活动可能影响差值）。这是正常合入后回收，未触发低磁盘应急清理。

## 记账与授权

91 设为技术关闭，主题 README/SYNC、任务图与 SCENARIOS 同步；86 只追加 Comments，41 与 p2.md 原字节保留。协调日志新增内容汇入 coordinator-ACTIONS，原 ACTIONS 继续追加。未写 90／92 来源树；两侧重型窗口结束即通知它们继续，90 已确认恢复两个暂停的外层调度器。

文档收尾检查：`pnpm docs:check` PASS，4 份受维护文档通过，交付归档按规则 excluded；`git diff --check` PASS。86 的 Comments 前正文、41 与 p2.md 原字节不变，非 `.scratch` 产品源码零差异。正常文档 hook 提交，不追加产品全量。
