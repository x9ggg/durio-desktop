# 57 审批记录失败修复

实现分支：`codex/p1-fix-57-recording-failure`，独立 worktree `/Users/nineofour/.codex/worktrees/durio-p1-fix-57-recording-failure/Durio-desktop`；基于 clean int `a6b1f45d0ac33e521cb16290d403ce41e1537602`，测量后正常快进合入 `017b0a5b1eb6da79bf5c81d1f42c77198632d477`。本票6份源码字节在合入时未变；随后仅原样移动cfg(test)接缝以满足Clippy。正常代码提交为 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，本票保持 open，实施者不关闭。

## 修复行为

已登记但尚未派发的操作在审批结束、首次审批登记或有效授权读取失败时，先经既有 `record_gap` 撤销 Run 派发资格，再复用 `not_started` 尽量保存真实未执行结局。审批写入失败的原错误和实际未落库状态保留，不伪造 Expired/Stale。

ToolCall 自身结果也写不进库时，不制造 raw 终态或结束时间；Run gap 明确保留“本次命令未执行”和不可靠记录的区别。gap 也无法写入时沿用现有内存失效事实，结果错误携带原审批原因，不解除 gate 或自动重试。共享文件步骤/keep 操作沿用既有 step/hand_back 接口，不把较早已执行的步骤或既有服务改写为从未运行。

产品变更仅在 `run_manager.rs` 的 `approve_access`、`ask_user`、`await_decision`、新增 `not_started_for_gap` 与 `record_tool_end`。测试复用真实 Manager → Gateway/Pi1.4 → 本机合成上游；新增 cfg(test) 参数接缝同时给 Hub 和 Workbench 指向同一临时 account-home/Library/Keychains，生产 Platform/default home 不改。有限测试显式跳过 Fx 的额外 PID/组清理，保持正常 Child 策略；只观察已登记且身份核对的正 PID。

## 当前确定结果

[最终7项索引](final-seven-green-1.json)与[完整源码冻结](frozen-green-source-1.json)：各1个精确 PASS，177份输入相互及前后完全一致，真实资源审计有效；同次实际 compiler-artifact 为本树来源、`features=[]`、`test=true`，首次实际 fresh=false，七项同 binary SHA `cf39cf2f746cc441e47786fdb226ec4aaeed53963dcdc37f804b529113609ad6`。

| 场景 | 最终 raw 事实 | 原始记录 |
| --- | --- | --- |
| 真实 Provider 取消后 stale 更新失败 | ToolCall NotStarted/有结束时间；审批仍 Pending | [RED](checks/stale-red-1/receipt.json)、[GREEN](checks/stale-green-3/receipt.json) |
| 真实期限到达后 expired 更新失败 | ToolCall NotStarted/有结束时间；审批仍 Pending | [RED](checks/expiry-red-1/receipt.json)、[GREEN](checks/expiry-green-2/receipt.json) |
| 首次审批 INSERT 失败 | ToolCall NotStarted；没有未保存的审批行 | [RED](checks/request-red-1/receipt.json)、[GREEN](checks/request-green-1/receipt.json) |
| 首次 effective SELECT 失败 | ToolCall NotStarted；保留真实读取错误 | [RED](checks/read-red-1/receipt.json)、[GREEN](checks/read-green-1/receipt.json) |
| ToolCall 结果自身拒写 | raw Running/无结束时间；gap 保留本次未执行事实 | [RED](checks/result-control-red-1/receipt.json)、[GREEN](checks/result-control-green-1/receipt.json) |
| gap 自身拒写 | raw gap 为空，ToolCall NotStarted；界面有内存缺口 | [直接控制](checks/gap-control-green-2/receipt.json) |
| ToolCall 结果与 gap 均拒写 | raw Running/无结束时间且 raw gap 为空；visible gap 同时保留原审批/结果错误与本次未执行事实 | [RED](checks/double-record-red-1/receipt.json)、[GREEN](checks/double-record-green-1/receipt.json) |

每例先保存无 Workspace/范围外副作用且未派发的独立快照；正常 shutdown 后回读最终 ToolCall 字段、终态 Run、无在途 Attempt/Terminal，并核对实际 Gateway/Fake 注册身份已结束。业务断言随后执行，Running 不遮住业务失败。未用外层信号、超时或额外清理取得通过。原始 stdout/stderr、计划、receipt、实际 artifact 与审计均在各检查目录。

## 历史与限制

- [上级重开原件](../README.md)的两项旧 `phase: green / TEST_FAILED` 完整保留，不改称历史 RED、不当作 K。本轮新 RED 的实际源冻结在 `sources/red`，额外 RED 冻结在 `sources/extra-red-1`；原有 K/S/INVALID/FAIL 不覆盖。
- 首轮 pnpm 触发自动 up-to-date 依赖预检，改写共享安装树7个 .bin shim 路径；[漂移记录](runtime-drift-20261107-1.json)、实际7个 shim 字节及新旧 SHA 保留。随后固定 Node 直连原 `evidence.mjs`，不再触发安装；当前[运行时3](runtime-manifest-20261107-3.json)绑定本工作树未变的锁与实际库/工具字节。
- int 合入74资源后外部参考锁变化，后续预检在 Cargo/fixture 之前拦下：[INCOMPLETE](checks/stale-green-2/receipt.json)、[唯一漂移](runtime-drift-20261107-2.json)保留。未把新 int 锁硬塞进旧源码范围；新绑定明确使用 own HEAD 的 SHA2a2d0ad9 锁。
- 初次 exact list 与首次 RED 发生实际重新编译，双 binary SHA/`sameAsList:false` 如实保留在 `red-compiler-artifact-binding.json`；后续 artifact 与实际执行同次保存，不冒称早先列表二进制就是那次 RED 的二进制。
- 本轮使用既有临时内存 CA/localhost TLS 测试机制，沿用用户当前专项授权；不追认历史授权时点。不涉及真实 Provider、真实 Keychain、系统信任、应用签名、TCC 或默认开发数据区；无 native/P1整体接受声明。

## 新覆盖与质量范围

[host-only 覆盖审计](coverage-audit-20261107-1.json)记录相同177项冻结输入上的7个精确插桩 PASS、独立资源 proof 与24份原始产物哈希。新 harness 实际为本树来源、fresh=false；编译完成即保存唯一二进制副本，原目标路径运行各用例，前后与冻结副本 SHA 均为 `72f94e81512dbb961c6f188cf1f502138300d4c20c03c659bfd97d7cffe04c81`。7份新 profraw 导出本轮 LCOV，SHA `ba53d76e51b2a641259d5f437b71c116621770f44224051fc6baa24a37190331`；没有复用旧 profile 或插桩普通依赖。

[本票质量审计](checks/quality-scope-1.json)使用这份新 LCOV：`approve_access` 7.0368、`ask_user` 2、`await_decision` 8.0691、`not_started_for_gap` 1、`record_tool_end` 7.1784，两个 cfg(test) 接缝均为1，CRAP 全部低于10。dryer 在阈值0.8下对三个相关生产文件与两个审批测试文件无重复候选。未改的大模块函数不在本结论内；当前不需为 CRAP 门槛追加正常控制。

Rust 覆盖窗口在 [coverage release](rust-release-coverage-host-1.json) 释放；结束后源码、脚本、runtime3、私有临时根与目标无句柄再次核对有效。

## 唯一位点的有限实际变异

[实际审计](actual-mutator-audit-1.json)与[执行计划](actual-mutator-sequence-2.json)：真实CLI只生成helper的 `key.0 → key.1` 一个自动位点，stale/expiry分别取得新PASS基线、有效业务失败和恢复PASS；[stale比较](actual-mutator-cli-1/stale.comparison.json)、[expiry比较](actual-mutator-cli-1/expiry.comparison.json)均为KILLED。六个精确用例、24raw、200项输入与全部资源审计有效，源内容只有预定token变化。原a08/a09位点已归并，本轮补对应场景不变量，不宣称运行过删除的旧位点。

实际工具把timeout或任意非零都标killed，结论以独立原始/资源/诊断审计为准。[真实公式](mutator-timeout-contract-2.json)绑定六份安装源及起止点、单位和clamp；实际CLI自然退出，总单调时长125.34099秒小于保守deadline下界6799秒，正常controller退出与每scope自然process另存。21:06:39Z在[变异release](rust-release-actual-mutator-1.json)明确释放窗口，无额外清理、外层信号、full/native。

实际baseline/mutant/restore host SHA分别为 `af5200f744377e5fbf9de36276758cab684da22e6325765ae9774d756088bb21`、`e048fb656d544a0ef17cd617c89288be5b604abb356408e9a5f2195a70b9f4dc`、`d367f6bea792f48c834651d3cff619fbce21bf3de0a6607e44e4923135119645`。恢复与基线不相同；恢复protocol为fresh=true，沿用worker从相同A6源码编译的库。元数据与实际库来源逐项保留，不把它描述为重新编译或单纯debug差异。

## 正常提交准备

[保存WIP/索引](pre-int-017b-1/binding.json)后正常FF至017b，6份本票源码未变；177项旧输入中仅已接受的前端owner fixture、tauri配置与锁变化，[适用边界](int-017b-post-merge-1.json)另存，不重写旧manifest。

4个共享入口已换成本树APFS副本。前后完整包/运行时/链接快照在 `private-runtime-1/`；首次PNPM error预检拒绝已保存，随后仅在私有树offline/frozen/ignore-scripts安装并保留error设置。包代码无变化、27个shim与3个元数据变化、两个root alias新增；来源INT全树未变，609链接与82shim均无其他worktree引用。8个Codex资源仅按74的cf40固定catalog本地clone/hash，[产品纯校验](checks/private-assets-verify-1/receipt.json)通过，没有执行Codex或下载。

[正常代码hook/full](normal-code-full-audit-1.json)已完整PASS，实际提交 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`：Node desktop367、Gateway48、工具夹具125；Rust930 PASS、0 FAIL、25默认ignored。首轮Clippy失败原件在 `checks/normal-code-hook-1/`，纯位置调整及相同body适用性在 `normal-hook-layout-fix-1.json`；没有加allow或行为修改。普通Popen保留前后HEAD/源SHA与stdout/stderr，成功HEAD变化不判SOURCE_CHANGED，未以check:evidence包裹git commit。

实际正常test binary SHA `e0871ed8bd26a5a45a5df9cc3cb553fe67fbe44127962f80a6b0d12bb0833e3d`已APFS冻结；源/22004不可变runtime文件/609链接后验稳定，[22:00:27Z release](rust-release-normal-code-hook-2.json)确认无Rust/目标句柄，后续仅归档与文档。详见[最终交付](RESULT.md)、[计划](PLAN.md)与[操作日志](LOG.md)。fresh merger/关闭仍由协调者负责，父47/76的接受仍归用户。
