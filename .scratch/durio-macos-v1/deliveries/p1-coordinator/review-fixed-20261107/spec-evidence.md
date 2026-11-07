# Spec 复审证据定位

固定只读工作树 `/Users/nineofour/.codex/worktrees/durio-p1-review-fixed-boundaries-20261107/Durio-desktop`，候选 `ccf3f654d9e9550afb3add8f421b937724541e2b`，tree `eba7333e2e5cfadd6264540e406ce4b2f12a56b4`。三点 diff 基线与 merge-base `7dfd0a07cd7c141468e624babb418bc1c058b5ee`。源码区间是一基行。以下为从实际入口推导的失败顺序和可验证的最小触发，复审未执行这些场景。

## 1. 51／63 覆盖写入最后门控

- Restore 正常入口 `main.rs:599–605`。在 `restore.rs:190–196,233–248`，先根据首轮计划确定路径，调用 `before_overwrite` 一次，用户选择后重做的只有磁盘和恢复材料预检。若批次有 A、B，首次 A 脏而 B 清，门控只列 A。此时产生 B 的新编辑，即使 B 草稿随后已经入库，也无后续查询，B 的磁盘会被恢复。WebView 用遮罩 div 显示门控，编辑状态由 Monaco 继续上报，源码没有随这次门控冻结模型（`EditorPanel.tsx:254–266`、`monacoBinding.ts:130–137,190–201`）。
- Pi file-write `run_manager/files/write.rs:143–161,183–205,322–339` 的最终 probe 之后要进宿主派发锁、提交首次基线及交出记录，再发执行帧（`run_manager.rs:2748–2768,2798–2821`）。`editorView.ts:1352–1360` 回报快照后仍可更新模型，`buffers.rs:179–185` 只对这次快照及当时已持久草稿匹配许可。快照答复后、交出前的新修改（无持久草稿）不会产生第二次门控。窗口可用已有 `dispatch_checked` 接缝钉住，并经现有 `EditorBridge::edit_without_a_draft` 更新模型（`test_support/editor_bridge.rs:68–95`）。Restore 可在只含 A 的真实 `Asked` 时更新 B 的模型后应答，再核 B 磁盘；也可用已有 `restore.rs:457–461` 接缝钉在最后副作用前。现有 Pi 暂停／停止测试是在最终 probe 尚在等待时先触发控制，或测试提交失败（`run_manager/tests/files.rs:925–1017`），两者均能继续使用。

## 2. 66 反复批准 Keep 的来源

- 首次 Keep A 从 `services.rs:66–75` 经 `keepable`（`terminal.rs:535–546`）得到 Run 的实例资源；`approvals.rs:129–134` 明定 Keep 每次都不被授权覆盖，所以 `run_manager.rs:2330–2340,2345–2375` 为本次 ToolCall 单独写审批，`2391–2403` 等该 ID 的真实决定。已有 Keep 审批也在 `3330–3339` 被排除在有效授权之外。
- 对 A 放置现有 `run_manager/tests/jobs.rs:60–62` 的窄 INSERT 失败。 `terminal.rs:634–638` 先写作业再改 owner，失败不改 owner；`services.rs:95–105,205–216` 返回正常退出码 1 的工具结果。移除该触发器、同一 Run 发新的 Keep 请求，必经新的审批 B。B 获批后 `services.rs:93–121` 却重新查询按 `ended_at, rowid` 升序的有效审批（`store/approvals.rs:219–231`），取该实例首个命中 A。成功接管把 A 放入 live.approvals。撤销 B 已入库后仅按 live.approvals 筛实例（`run_manager.rs:1331–1349`、`terminal.rs:647–659`），作业继续服务。该触发可以沿用 `keep_answered` 和真实监听夹具，断言第二次 Keep 成功、撤销 B 后收束同一实例。用户 66 裁定要求“用户批准后宿主调用已实现的同一接管入口。拒绝、Run 停止与撤销都要有确定结果”，并选择撤销路径记录失败也照样停止（`.scratch/durio-macos-v1/deliveries/66-background-job-handoff/design-question.md:52–56`）。

## 3. 62 对象不同且版本值相同

- 用真实批次创建 `made/`，显示并保留其逐文件接受请求。在同一已登记根内将目录移走，在相同名字创建另一个目录（可放入用户新文件）。`reviewView.ts:89–107` 和 `crates/protocol/src/app.rs:2372–2386` 只传路径和版本；`review.rs:312–355` 验证当前磁盘版本值，`680–704` 返回类型或摘要，目录无身份。 `review.rs:183–200,570–586` 因此接受并将替换对象展示为已接受。结果 checkpoint 确有独立对象身份（`review.rs:437–444`），Restore 使用它（`restore.rs:520–542`）。本例不需要并发微时窗，也不涉及未登记根、hardlink 或 Restore 的同一父目录叶对象残余。

## 4. 74 固定运行时核验

- 从正常 staging 测试候选起步，替换合成候选中的 Node 文件内容并把 `resource-manifest.json` 该行摘要改为替换字节的 SHA-256，其余内容保持。 `scripts/tier-a/stage.ts:106–120` 在 staging 输入侧使用锁文件，`203–207,210–224` 的校验入口只用必需路径清单、候选自报的 SHA 和前端文件检查（`68–78`）。CLI 因此继续返回通过。现有 `scripts/tier-a/stage.test.ts:70–93` 只换文件不换摘要，能捕捉偶然内容变化。 `161–171` 的删除案例已经要求校验独立识别同步修改自述清单的候选。复验只需相同受控 stage fixture，涉及已实现的 unsigned 资源校验。

## 其余本轮范围

- 登记根替换在基线、批次结算、手工解除遗留写入者及审阅入口均已有登记对象检查，CleanOnly 的后代在实际父项成功之后绑定新目录身份。保留旧 M37 空身份材料的保守恢复语义及已接受的叶对象残余。
- 规则删除与用户终端派发及输入共用实例表锁，重启保留原 Workspace 与捕获的旧实例，条件插入拒绝同一旧实例的第二个后继。Agent Stop 与工作台 Keep 的归属互斥，Pending／Lost 与已确认退出分别表达。第 2 项是另一条 Agent Keep 审批身份链。
- 检查结果的命令字节及当前必需性核对进入真实判定路径，同路径替换工具重验能使旧结果失效。输入普通文件与忽略规则走登记根句柄及有界读取。57／61 最终资源身份及等待窗口归既定修复组。
- Quit Review 的“不保存”只保存选择。正常最终提交中草稿修订和 M38 退出证明同一事务，重启核对对应 marker token；显式“仍然退出”沿用 73-A。组合产品 `3febaaad` 正确平台 hook Rust 1033 passed／25 ignored 等据整合记录复用。q2 的四轮实际操作属于 `51298c75` 的隔离运行，SQLite 同次观察待选写入早于首草稿修订 202 ms，后段读回确实落盘且 Monaco 保留 z。两条 writeFirst 缺实时模型 token，原因不推断。原始 90 秒超时仍记失败；32 秒取消后强退与自动短窗证据分开。只核对归档和原始 AX 摘录／截图索引，JPEG 本体未重看。
- 临时 NOTICE 与 provenance 使用独有目录再 rename。74 Host、签名、TCC／Keychain 和具体 Tier A 候选，69／70／71 M39、75 同毫秒价格，以及 47／76 用户接受不进入这次结论。未运行 Rust、Node、全量检查、原生 GUI、真实模型或签名流程，未访问默认数据和 target。
