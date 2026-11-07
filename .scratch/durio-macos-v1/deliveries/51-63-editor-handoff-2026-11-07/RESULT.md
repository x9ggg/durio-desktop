# 51／63 写入交接复审修复

Pi 文件写入与 Checkpoint Restore 在实际覆盖前取得按真实目标的编辑器交接。WebView 先保护对应模型，再回报未保存内容。Rust 持有交接直到实际写入路径结束，IPC 回执随后恢复编辑。遇到未许可的模型时先释放，再等待用户选择。Restore 在每次选择后重新预检并重取整组交接；已许可的 A 版本不能授权 B 的新编辑。结构升级无需迁移，线上的事件与请求 DTO 保持现有形状。

- 打开或切换同一真实路径沿用交接，包括旧答复时没有标签的文件。主编辑器、Diff、行尾与保存入口共享同一状态；已有保存先完成，恢复草稿和树移动产生的新模型等待目标释放。重挂先装新监听，再向宿主确认旧交接结束。回执异常时按宿主确认恢复，连接仍失败时保留保护并显示原因。
- Monaco 0.57 的实际 `IWorkspaceEditService` 覆盖异步多文件编辑。待交接结束后重验原模型与版本，仍有效时委派原服务，保留原编辑及撤销逻辑。该适配使用锁定版 0.57 导出的 Standalone 服务入口；相关依赖升级应按同一入口重验。
- 57 的登记根与工具链、临时批准对象、最终派发锁及首次封存顺序已包含。59 的收束未决按现行 Lost／Pending 与 WriteSlot 处理。恢复编辑只表示本次编辑交接结束；失联命令的物理写入结果按既有记录，磁盘与未保存内容仍按版本与监听对照。

## 验证

| 层次 | 结果 | 原始证据 |
| --- | --- | --- |
| 宿主 RED | 从 `63573bb5` 上的产品原字节复现两个缺陷。Pi 的实际派发前接受键入后写盘，Restore 等 A 决定时编辑的 B 未获选择便恢复。 | [宿主 RED](checks/02-03-host-red/receipt.json) · [实际编译与监督器](checks/red-platform-binding.json) · [独立核对](checks/root-51-final-handoff-red-audit.json) |
| 宿主 GREEN | 在 57 来源 `f42b7d49` 加本轮产品上 20/20。钉住真正的 dispatch 与 Restore before_write，覆盖等待选项、恢复重检、保存进基线、暂停、停止、交出事务失败、迟到回执、重挂和退出取消。 | [最终 GREEN](checks/06-host-green-final-receipt/receipt.json) · [实际编译与监督器](checks/green4-platform-binding.json) |
| WebView 控制器夹具 | 同路径重开／换 owner 的 Node RED 后，实际控制器与绑定矩阵 156 项通过。另有正常全量 hook 执行。 | [RED](checks/01-editor-red/receipt.json) · [覆盖矩阵](checks/08-editor-coverage/receipt.json) |
| 真实 Monaco | 缓存 Chromium 中真实 F2 和 TypeScript worker 发出 A／B 批量编辑，B 单独保护时两处原文保持，释放后一起应用。Esc 对照保持原文。 | [浏览器原件](browser/README.md) · [结构化核对](browser/audit.json) |
| 质量 | 新增及受影响函数实测 TS CRAP 最高 9.0、Rust 最高 7.0。dryer 0.8 仅报主入口原有两处重复。工具抽样 TS 路径 3K、bulk 5K；前端路径忽略和 Restore 过早释放均有通过基线、同一用例业务失败与源码恢复的有效独立对照。 | [TS CRAP](quality/crapper-ts.txt) · [Rust CRAP](quality/final-rust/crapper.txt) · [路径变异](quality/path-guard-compare.json) · [Restore 变异](quality/restore-early-release-compare.json) |

早期无效或失败原件保留。05 的覆盖报告因临时磁盘不足失败，后续 08 成功。组合 Rust 首轮有两条夹具借用编译错误，第二轮修正后一个旧夹具在早期短交接尚未解除时输入，等待真实回执后通过。首次浏览器 CLI 需要缺失的缓存版本，随后显式选择已缓存 1243。bulk 工具首轮有一个无 token 参数分支存活，使用真实 Rename 的参数形状复测后杀死。

本轮实机编辑层为真实 Chromium／Monaco。Tauri 交接由宿主与 Node 跨层夹具验证，原生 App、真人 IME 和 Tier A 原生验收仍需各自的证据。合成账户和固定依赖仅用于临时测试，未使用真实 Provider 或 Keychain。

## 本地产品提交

产品 `8301138226cbfc1a89b77c69ccbabf085e866073`，tree `6bafd481738dd35a9dcab9a9f22d23ae5f9d6db9`。分支 `codex/p1-repair51-final-handoff`。钉在集成 `18bb585c3675909d077b2bc3c77c678d183f8ae1` 之后；相对宿主 GREEN 来源 `f42b7d49` 的集成基点只增加八个纯档案路径。最终 hook 相对 GREEN 的可执行输入差异为一个夹具断言改借用字符串，产品字节相同。

普通提交 hook 的 `pnpm check` 已通过。Rust 1051 通过、25 项既有 ignored；Desktop 412、Gateway 48、脚本夹具 131 通过。协议生成一致性、格式、类型和 Clippy 通过。第一次 hook 在夹具克隆触发 Clippy，原始输出保留。第二次完整通过后用实际 compiler 及 supervisor 链接补证；首个读绑定命令引用了不存在的第一次 compiler 日志，随后只读第二次原始日志即完成核验。见 [完整 hook](checks/product-hook2.stderr.txt) 与 [平台绑定](checks/hook2-platform-binding.json)。

51／63 维持 open，交协调者独立整合与复审。完整操作与证据适用范围见 [LOG](LOG.md)。

真实 Chromium 的 Monaco 观察与已绑定的 Rust／Node 夹具覆盖各自入口。实际 Tauri/WebView 的长 IPC 回执还需要新候选上的原生回读。旧 q2 绑定 `51298c75`，其验收范围止于旧交接。51／63 在整合、独立复审与该项原生验证完成前保持 open。最小真实 Restore 方案已准备，见 [原生复核方案](NATIVE-PLAN.md)。
