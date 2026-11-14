# 88 本地集成与技术关闭

2026-11-14，fresh merger `merge_88` 只承担合并、验证、记账与回收。票 88 已本地 closed，Resolution `completed（技术关闭，待用户接受）`；父票 86 保持 open。

## 来源与合入

- 起始 INT：`62ee65556312d2798a802ac755bd913e58178dc9`；来源 `ticket/88-git-identification-and-tree-status`／`87ee8bc315ee75952bf650284628d222d4c815cf`，产品 `4595b66b93e54835ec5aacd5ef6de9cd05eab59f`；接管时两树均干净。
- 先将 INT 合进票树。两处文本冲突分别是相同版本／特性的 git2 依赖说明，以及 `test_support` 中 `git`、`git_environment` 的模块声明；保留说明和两套模块，没有行为修复。42,632 个 tree 条目逐项核对，除这两处组合外与双方三路合并预期完全一致；Cargo.lock 在两侧原本相同。
- 正常合并提交 `2a239255dd28f86ea0f587d7f4df9097ea38c60c`，tree `522a830716e8466279f59b4f39365bda40604cb1`，随后 INT 正常 fast-forward 至该提交；未绕过 hook。产品读取、监听和视图源码／测试原字节不变，17 份来源清单仅 Cargo.toml 注释及 test_support.rs 的额外模块声明发生组合。
- 所有重型动作经 heavy.sh，实际取得锁后核对磁盘；完整检查开始可用 102,506,946,560 bytes，INT 聚焦开始可用 102,360,596,480 bytes，均大于4 GiB。INT 使用自己的 target，随包 Node 与来源树哈希相同。

## 证据适用性与检查

持久原件：`/Users/nineofour/Durio-artifacts/p2-git-86/88/`；本轮位于 `merger-20261114/`，入口为 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)。

- 2101 份原件 SHA-256、220 份 receipts 的660份 plan/stdout/stderr 哈希、17份交回产品源码全部一致。原件未改写。18份 RED 记录为实际 TEST_FAILED，诊断覆盖仓库识别、状态、复制、元数据、submodule、Workspace门控和视图行为；错误参数的 `red-relations` 保持 COMPILE_ERROR，不计有效 RED。历史改名的 submodule 用例保留原名和断言。
- 56 个变更产品函数 CRAP 均 <10，最大8.006；前端最高7.0。dryer 的 ≥0.8 旧重复只涉及未改的 toolchain_status/model_settings；变更函数为零候选，不扩大范围重构。
- Rust45、TS31，共76个当前有效 KILLED，逐项核对 baseline／mutant／comparison 的原件与哈希。读取、监听、视图函数未因整合改变，复用原度量与变异；旧存活、无 receipt／超时、无效入口和覆盖率失败记录仍保留。
- 同步后正常 merge commit 的 mandatory **完整 pnpm check PASS**：desktop455／Gateway48／scripts145；Rust1155 passed／0 failed／26 ignored。协议生成、格式、文档、类型与 Clippy 通过；原始输出为 `ticket-merge-commit/{stdout,stderr}.txt`，机器摘要 `merged-full-check.json`。不将忽略项算通过，不为收尾再次重复该确定性全量。
- INT 稳定 `2a239255dd28f86ea0f587d7f4df9097ea38c60c` 上 **宿主／监听／Git环境35/35 GREEN，视图13/13 GREEN**；两份 receipts 输入前后相同且与并入源码一致，原始产物哈希再核验。额外 Git环境用例验证与87共享依赖／夹具组合；后端由INT自己的target编译。

## 验收与限制

八项自动验收映射见 [实现交付](README.md#验收逐项映射)。场景3（损坏仓库带原因、旧状态清空）自动通过；场景2仅状态读取哨兵与index不变成立，Diff由90补齐。薄呈现组件与Tauri封装没有原生UI证据；按已确认宿主接口及纯视图接缝验收，不扩展为P2整体验收。

保留88的所有历史失败／无效尝试与自主裁定；本merger没有新增产品裁定。87的历史单次缺输出失败未定因仍为全局限制，本次完整组合通过不证明其根因消失。最终候选固定后的Standards／Spec双轴评审及最终完整检查仍由后续流程执行。

## 正常 worktree 回收

- 来源路径 `/Users/nineofour/Durio-desktop/.claude/worktrees/88-git-identification-and-tree-status`；保留分支及合并后HEAD `2a239255dd28f86ea0f587d7f4df9097ea38c60c`。
- 原`.metrics`、LCOV、profraw/profdata、对应仪器化二进制与生成schema共24份、94,247,839 bytes均复制到持久目录并核验同字节，见 `ignored-preservation.json`。未将原件仅留在待删树内；通用构建与依赖缓存不冒称证据。
- 删除前 tracked／untracked状态空、HEAD为INT祖先、lsof无打开文件或cwd占用。正常`git worktree remove`成功，未使用force，分支仍为上述HEAD；结果见`cleanup-result.json`。
- 可用空间 102,331,203,584 → 109,425,553,408 bytes，差值 7,094,349,824 bytes（并发活动可能影响差值）。这是常规合入后回收，未触发低磁盘应急清理。

## 记账与授权

同步88的State／Resolution／Delivery record、主题README／SYNC、任务图与SCENARIOS；86只追加Comments，41与p2.md保持原字节。90／91／92前置已满足，由协调者分派。协调日志新增记录汇入coordinator-ACTIONS，原有行动日志保留。

只用临时数据、合成凭证和假上游；无原生UI／真实Provider／真实Keychain／TCC、无默认数据区App、无推送／main合并／GitHub写入。

文档收尾检查：`pnpm docs:check` PASS，4 份受维护文档通过；交付归档按项目规则 excluded。`git diff --check` PASS；产品无差异，86 的 Comments 之前正文以及 41／p2.md 原字节不变。正常文档 hook 提交，不重跑产品全量。
