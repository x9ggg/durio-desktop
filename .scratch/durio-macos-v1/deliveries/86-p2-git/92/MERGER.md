# 92 fresh merger：ToolCall 的 Git 效果

## 集成身份与证据

- 起始 INT `01cb8b5c2ff2da08825d784b15e36d5722e13446`；冻结来源 `ticket/92-git-effects-on-tool-calls`／`374204aa751d2ae3d5288d7acf7daa6773ca8916`，实现产品 `e597eb9ec81fed280aa8c11e100b6896cfe47e15`。两侧开始时均干净。
- 先同步当前 INT 到来源，正常合并提交 `17bed633badc6ed1aa1ce361ee83d89a99534ba8`，tree `75e5dc673f4fe842716495ef7cd5133dd9ccf305`；再正常快进 INT 到该提交。后续只有交付记账，没有产品修改。
- 原件根 `/Users/nineofour/Durio-artifacts/p2-git-86/92/`，原冻结交付 `frozen-delivery-374204aa/`，merger 原件在 `merger/`；机器索引见 [MERGER-ARTIFACTS.json](MERGER-ARTIFACTS.json)。1,391 份来源原件已建立 SHA-256 清单；116 份 receipt 的 348 份 plan/stdout/stderr、56 份历史比较绑定、24 份最终产品与夹具源文件均核验一致。
- 13 组 RED 对应实际目标行为失败；编译失败、错误路由、缺失回执、超时与历史存活均保留。当前 35 个工具候选为 34 有效 K＋1 等价存活，10 个补充语义候选全部有效 K。等价项仍为 SURVIVED，不改称 K；证明与失败归属见 [实现变异清单](mutation-final-summary.json)。
- 36 个变更产品函数 CRAP 最大 9.0，dryer 无 ≥0.8 候选。合并后 35 个函数所在输入保持原字节；协议生成函数只组合双方已有声明，实际刷新覆盖率与 crapper 后 CRAP 3、覆盖率 100%，dryer 无重复。未增加条件或变异点，沿用仍适用的 44 个有效 K。

## 迁移与合并验证

两处显式冲突分别为 store.rs 和生成的 TypeScript 协议。保留 INT 已有全部 41 项迁移的原顺序与原字节：41 为 `code_checkpoint.git_capture`，只在末尾追加 42 `tool_call.git_effects`。共用合成旧库 helper 保留两列 DROP；91 的旧检查点夹具回退到 41 之前时，也撤去后续的 git_effects。92 自身按目标迁移定位旧版本。没有覆盖列、重排既有迁移或放宽断言。生成协议由合并后的 Rust 源重新生成；其余自动合并只组合双方接口、模块与既有测试修正。

来源正常完整 pre-commit `pnpm check` PASS：Rust 1,186 passed／0 failed／26 原有 ignored，desktop 480、Gateway 48、scripts 145 passed／零 skip；协议、格式、维护文档、TypeScript 与 Clippy 全部通过。暂存 tree 等于提交 tree，工作树干净，425 份非 `.scratch` 受控文件与 INT 相同。保留正常 hook，仅禁用本次 Git 提交签名。

INT 独立 target 的稳定回归为 Rust **339 passed／4 原有 ignored**、前端 **41 passed**。覆盖 Git 效果、真实 Gateway 断开、文件步骤、暂停／停止、核心库旧 schema、只读 Git、批次、审阅与恢复；三项两票明确要求的旧 schema 回归均通过。229＋4 份输入前后及当前相同，原始产物哈希一致。

首次 INT 计划继承 expectedTests 时漏在 argv 加入两个顶层记录失败用例；Cargo 实际 337 passed／0 failed／4 ignored，但工具如实判 `INCOMPLETE`。原回执不改判；补齐两项筛选、保留所有预期用例后，在新目录得到上述完整 PASS。另一次只读迁移核对脚本错误假定 `];` 前有换行，修正提取边界后确认原 41 项迁移完全一致；未修改产品来适配核对脚本。

## 验收边界

七项验收映射见 [实现交付](README.md#自动验收)。P2 场景 13 的 ToolCall 记录切片通过，历史标记与跳转仍待 100；场景 14 的快照失败「未采集」切片通过，本票还验证终端交叠归属，面板并发归属仍待 100。整场景 13／14 均不记完成，父票 86 保持 open。自动接缝不代表原生 UI 或真实模型验收；最终产品候选的 Standards／Spec 双轴评审及完整检查仍待后续流程。

沿用原实现 Comments 的前后观察、可达差集、分支前移和中性 HEAD 文案裁定，merger 未新增产品裁定。未运行原生 UI、真实 Provider／模型、真实凭证／Keychain／TCC 或默认应用数据区；未推送、未合 main、未写 GitHub。87 的历史单次失败限制保持不变。

## 证据保全、回收与记账

来源 ignored 原件 337 份、104,239,893 bytes，以及刷新度量后的 6 份、4,697,397 bytes 已复制到持久目录并逐 SHA-256 核对，包括原始 profile、LCOV、覆盖二进制、变异候选、度量与生成 schema；常规依赖及构建缓存不作为原始证据保留。

来源 tracked/untracked 为空、已被 INT 包含、lsof 无文件或 cwd 占用后，正常 `git worktree remove` 成功，未使用 force，分支保留在 `17bed633b`。可用空间 87,622,852,608 → 96,530,202,624 bytes，实测差值 8,907,350,016 bytes（可能受并发活动影响）。这是正常集成后回收，未触发低磁盘应急清理。

稳定 INT 聚焦 PASS 后即向协调者、93 和 95 交回产品 HEAD/tree 并释放 heavy；95 可复用 GitOperation。92 设为技术关闭（待用户接受），同步主题 README/SYNC、任务图与 SCENARIOS；86 只追加 Comments，41 和 p2.md 保持原字节。协调日志汇入 coordinator-ACTIONS；来源分支与原始失败证据保留。

收尾 `pnpm docs:check` PASS：4 份受维护文档通过，交付归档按仓库规则 excluded；`git diff --check` PASS。核对 86 Comments 前正文、41 和 p2.md 原字节不变，非 `.scratch` 产品零差异。正常文档 hook 提交，不重复已通过的产品全量检查。
