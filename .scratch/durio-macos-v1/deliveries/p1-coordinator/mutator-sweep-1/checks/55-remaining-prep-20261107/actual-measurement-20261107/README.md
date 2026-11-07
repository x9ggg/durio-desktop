# 55：两个有限点的实际测量

`a66` 和 `a79` 均有有效 K 证据：各自 **PASS → 精确业务断言失败 → PASS**，两份项目 compare 均为 `KILLED`。六次执行的 v2 controller、实际 Cargo artifact 与资源审计全部有效，`signals_sent=0`。第三点 `p01` 未运行、未计 K；本包不关票。

产品绑定保持 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`，实际 receipt HEAD 为 `1927b9d409334eea1315411401b172ce4e8f8b16`。root 核对最终 61 pin `01b4ce0d` 的差异后允许沿用两个 scope 的窄绑定；[context](61-narrow-binding-context/README.md) 单列可达的 cfg(test) 只读 Supervisor 观察差异。这里不声称对整个 01b4 树测量。

当前实际候选为 [bound5](../bound-7511556b-5/commands.json)。[result.json](result.json) 串联实际 source/runtime、六份 stage artifact、资源审计、恢复及 compare；[post audit](group2/post-audit-before-release.json) 和 [release](group2/release.json) 记录最终正常收束与窗口释放。

| case | stage | 实际结果 | 派发数 | Cargo 命令耗时 |
| --- | --- | --- | --- | --- |
| approved-run | baseline | PASS | 1 | 28.794s |
| approved-run | a66 | TEST_FAILED | 0 | 28.645s |
| approved-run | restored-a66 | PASS | 1 | 28.027s |
| missing-node | baseline | PASS | 0 | 1.463s |
| missing-node | a79 | TEST_FAILED | 0 | 28.034s |
| missing-node | restored-a79 | PASS | 0 | 27.242s |

## 实际失败归因

- [a66 compare](../bound-7511556b-5/runs/approved-run/a66.comparison.json)：真实一次性 Approval 已为该 Run 记为 approved；单点 `key.0 → key.1` 让实际 ToolCall 丢失授权，`access=[]`／`grant=null`、NotStarted、外部写入缺失，最终真实续轮输出 `SYNTHETIC_OUTSIDE_REFUSED`。同一目标在唯一写入断言失败。基线和恢复均执行一次，实际 grant 带 Approval 来源，工具输出 secret，最终 `SYNTHETIC_OUTSIDE_SEEN`。
- [a79 compare](../bound-7511556b-5/runs/missing-node/a79.comparison.json)：Run 受理后经真实 relay `BeforeDecision` 只移除自己的合成登记 Node。基线和恢复的诊断包含精确 Node 路径与 `Missing`；`!= → ==` 改为指责仍为 `Matches` 的 npm，漏掉 Node，在同一目标的精确诊断断言失败。三阶段均零派发，独立无副作用快照有效。

## 首失败与有限夹具适配

原 [bound4 baseline](../bound-7511556b-4/runs/approved-run/baseline-1/receipt.json) 首次实际编译为 `COMPILE_ERROR/E0433`：`measurement55.rs` 缺 `SendSeam` import。它没有启动测试或 fixture，审计为 INVALID，不能算 RED／K。原 bound4 所有文件及失败后审计保持原字节。

root 授权只补 `use crate::relay::SendSeam;`，在 [新 bound5](../bound-7511556b-5/metadata-installation.json) 更新 source／fixture SHA 和 group；293 份源只有该 fixture 的这一行变化。剥掉该行即与旧 fixture 完全相同，v2 controller、业务断言、其余 292 份源、22000 个私有依赖文件及 595 links 不变。新 group 先保持 false，静态核对与默认 gate125 通过，再单独封定实际窗口。没有再次克隆 worker／runtime。

第一次运行前 helper 还把 `141ca965` 误认成 artifact basename；当场停止，未启动 Cargo。它实际是普通二进制 SHA 前缀，后续按完整 SHA 确认 `durio_desktop-3dc79e5bfb07947a`；[首预检失败](group1/first-preflight-failure.json) 明示初始完整报告未落盘，原工具 stderr 未冒充为新 raw 文件。

## 实际编译与资源边界

先用 APFS `cp -c -p` 保存普通 `141ca965…` 二进制、`.d` 与 fingerprint 原件，仅删除必要的普通 desktop test compiler hash，让正常 Cargo 重建当前 worker；没有删除 libs／objects／targets，COV `5cfe…` 未动。共享依赖缓存的来源和 35 份 crates／Cargo 源字节核对单列，未声称全部依赖独立 fresh。

每阶段以实际 Cargo JSON 的 own manifest／main.rs／test=true／features=[] 选择 artifact，核对二进制里的两个 FQN 与 fixture marker、`.d` 的 fixture 路径并 APFS 保存。所有 baseline／恢复 artifact SHA 同为 `fea091d040910e22154dcbee9c2e912ff8c05a4054b8c5920f92c5eae686df60`；两个 mutant 各有不同实际 artifact。大二进制保留在本树 ignored 私有目录，原路径／SHA 在每份 stage binding 中；Git 只归档小型证明与原始 receipt／stdout／stderr。

六次均由 v2 `Popen` 内层 900s 普通完成，外层 evidence timer 为 2147483647ms。没有执行 timeout／TERM 路径，未发额外信号。正常有限命令、Run stop／Fx shutdown 先完成，之后资源 proof 回读 owned PID/start、Collected unforced、Run／Attempt 终态、无 Terminal／holds 和临时目录收束。没有额外裸 PID／组／SQL 枚举清理。

最终完整复核源码 293、私有 runtime 22000／595 links、tools 和 shortTMP 身份，源为 baseline；shortTMP 空、无 active Rust／target-worker open-files。gate 与 scope 已 false／空，实际拒绝 125；Rust 窗口在归档前释放。后续此树不再读取或使用共享 target。

## 验证范围

完成本次授权的六个 exact 执行、两个 compare 和审计；首 compile INVALID 完整保留。未运行 probe／全量测试或额外 native 验收，未运行真实模型、真实 Keychain／默认数据或签名／TCC 操作；没有产品修改、INT 写入、关票、push、main 或 GitHub 操作。

本轮动作见 [LOG](LOG.md)。文档入口与普通 archive hook 的原始结果单独保存；归档 Markdown 被项目规则 excluded 时只记 SKIP。必要检查完成后不重跑这六个已绑定执行。
