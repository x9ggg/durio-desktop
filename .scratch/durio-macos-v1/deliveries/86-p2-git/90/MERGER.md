# 90 fresh merger：仓库改动、Diff 与恢复预检整合

## 集成身份与结果

来源 `ticket/90-uncommitted-changes-and-diff-targets` 的正式交回为 `a5da9770f799ff9d727a1a22ca474753eeb9e3b9`，原产品为 `2184ab90c23444631843f0657b370389fe095432`。先把当前 INT `ba1f5c2cda9fbb643f9f1d22e6f5fc106221bb68` 合到来源；三处冲突分别为 Git 模块声明、Tauri 命令声明、ReviewPanel 接线。保留 90 的 Diff／Session 范围与 91 的恢复预检、取消／继续流程，没有新增产品判定。

正常合并提交 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b`、tree `d3a9e35c916c7ebdc3a4b66e12f9c004cedff43a` 已快进进入 `int/p2-git-86`。来源完整检查和并入后受影响检查全部通过，票 90 技术关闭（待用户接受）；P2 场景 1、2 自动通过，93／94／95 的前置满足。协调者已从该产品提交启动 93，后续记账不改变产品字节。

## 证据与度量适用性

- 独立校验原清单 2763 个文件、243 份 receipts 的 729 份 plan／stdout／stderr 哈希，全部一致；19 组 RED 均为实际目标断言失败。128 次原始变异运行的 baseline／mutant 与 compare 绑定全部匹配。
- 当前不同候选为 110 个：工具 99 KILLED＋1 等价存活，另 10 个手工语义点全 KILLED。历史总运行 126 KILLED＋2 SURVIVED 包含重测，不冒充不同覆盖点；早期 staged-group-source 存活与修复后 K 同时保留。`chooseDiff` 的 `?? → ||` 在内部五个非空字符串或 undefined 的闭集上等价，原件仍为 SURVIVED。
- 原实现 77 个变更函数 CRAP 全部 <10，最大 9.375。合并后逐函数字节比较有 74 个完全相同，沿用原度量和对应变异；只改变 `main`、`typescript`、`ReviewPanel` 的组合接线。对这三处重新执行实际 crapper：CRAP 为 2、3、6；协议生成器使用当前源码重新采集 100% 覆盖，React／Tauri 包装按 0% 覆盖评分，不冒称原生 UI 覆盖。实际 dryer 只返回原字节未变的 `toolchain_status`／`model_settings` 重复，未涉及新组合函数。
- 原 `green-diff` 的 Unverified 失败、修正后的 GREEN、原产品 commit 外层 `SOURCE_CHANGED` 全部原样保留。后者由正常 git commit 改变 HEAD 造成，输入哈希不变且实际 hook PASS；不将其重标为 PASS 或变异基线。

## 来源与并入后检查

来源合并提交经过正常 pre-commit 完整 `pnpm check`：协议、格式、文档、类型、Clippy 与测试全部通过；Rust 1172 passed／0 failed／26 既有 ignored，Node 477＋48＋145 passed／零 skip。419 个产品／配置输入与提交的 tree 绑定，提交前后产品原字节一致。该完整检查满足来源侧验证，不重复跑来源聚焦用例。

INT 在稳定 `4541715f` 上，以独立 target 重跑 Git 读取／Diff、审阅、恢复、基线、批次、监听、旧 schema 回归及相关前端纯视图／控制器：Rust 148 passed／1 原有 ignored，前端 76 passed；208 个 Rust 输入与 91 个前端输入的前后及当前哈希均一致，原始产物全部复核。测试前和取得每次重型锁后均核对可用空间 ≥4 GiB。并入后 PASS 立即交回产品 HEAD/tree 并释放 92 的重型窗口；92 已确认恢复原 dispatcher，无遗留暂停。

P2 场景 1 由真实部分暂存两组、真实三个版本及各自 Diff 标签证明；场景 2 与 88 的状态哨兵组合，当前宿主 Diff 测试验证 hook／filter／fsmonitor／credential helper 不执行、index 原字节不变。其余范围见[逐项自动验收](README.md#逐项自动验收)及[十五场景索引](../SCENARIOS.md)。

## 原件保全与正常回收

原件根为 `/Users/nineofour/Durio-artifacts/p2-git-86/90/`；本轮记录在 `merger/`。机器索引见 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)，含 `initial-audit.json`、`mutation-binding-audit.json`、`source-validation.json`、`function-reuse.json`、`merge-metrics-commands.json`、两份 integration receipts 及 `integration-audit.json`。

合并度量前保全来源 ignored 原件 31 份、95,167,933 bytes，包括原测量结果、LCOV、profiles、覆盖二进制和生成 schema；合并度量后的当前副本另存 28 份、2,819,604 bytes。各副本 SHA-256 均核对，普通 node_modules／sidecar／构建缓存不当作证据归档。

回收前来源 tracked／untracked 为空、HEAD 已被 INT 包含、lsof 无打开文件或 cwd 占用；正常 `git worktree remove` 成功，未使用 force。分支保留在 `4541715f4f0ee3c176d297c80b6c63fef9c9fe9b`。空间 90,418,929,664 → 96,748,322,816 bytes，实测增加 6,329,393,152 bytes（并发活动可能影响差值），不属于低磁盘应急清理。

## 限制与记账

技术关闭只覆盖票 90 自动切片，不代表用户接受或 P2 Git 整体验收。保留 90 的原自主裁定；merger 未新增产品裁定。未做原生 UI、真实 Provider／模型、默认应用数据区、Keychain／TCC、远端 Git、main 合并或 GitHub 写入。87 历史单次检查失败未定因限制保留，最终候选的 Standards／Spec 双轴评审与完整检查仍待后续。

README／SYNC／任务图／SCENARIOS 同步；86 只追加 Comments 并保持 open，41 和 p2.md 原字节不变。协调日志汇入交付目录，行动理由继续追加；最终仅文档差异经过 docs:check 与正常文档 hook，不重复产品全量。

收尾检查：`pnpm docs:check` PASS，4 份受维护文档通过，交付归档按项目规则 excluded；`git diff --check` PASS。保护文档和产品输入逐字节复核无差异。
