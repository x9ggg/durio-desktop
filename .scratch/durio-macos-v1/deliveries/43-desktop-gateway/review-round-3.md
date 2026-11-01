# 票 43 第三轮固定候选评审（2026-11-02）

候选分支：`codex/p0-43-desktop-gateway`。HEAD/基线：`e7c47be505afe9a695e81131d74e13e5b4bf5ac0`。实现仍全部未提交，index 为空。快照 manifest SHA-256：`b26632d9f6518431dc8605b3245b5dbc950ec06faa1d6df95a5a0ccef0f433ee`。121 个冻结文件与工作区一致。

范围：第二轮评审剩余 3 项修复及其直接影响的回归，保留此前 5 项闭合结论；不开新 P1 门槛。两位 reviewer 均从全新上下文分别执行 Standards 和 Spec 评审，主评审核对修复差异、相关测试与交付记录。

## Spec

**本轮通过：原 S1、S2 闭合，新增实质 finding 0 项。**

- S1，EPERM：平台实现只将 ESRCH 映射为确认消失，EPERM/其他错误原样返回；terminate 只在确认 `Ok(false)` 时报告成功，超时后持续无法探测为 `Unconfirmed`，正常协作与升级清理仍有界。相关源码：`crates/platform/src/macos.rs:37`、`apps/desktop/src-tauri/src/gateway.rs:363`。权限拒绝和既有普通退出回归与逻辑一致。对应票 43 第 5 项。
- S2，Hello 元数据：身份认证之后、状态发布之前检查元数据中是否包含当前 token，命中时整帧拒绝并使用固定错误描述。mint_token 产生 hex，因此序列化不会通过字符转义隐藏完整 token。相关源码 `gateway.rs:319`，真实启动链回归 `gateway.rs:839`。对应票 43 第 4 项。
- 未发现本轮相关缺失、错误实现或范围蔓延。既定 P0 排除项不重新作为阻断要求。

## Standards

**本轮修复通过：原 T1 闭合，新增硬违规 0 项、可选代码气味 0 项。**

- T1，验证器异常：`packages/gateway/src/hostFrame.ts:23` 先验证 protocolVersion 的数字类型，随后才将值写入描述，消除未知对象强制转换的异常根因。
- `packages/gateway/test/control.test.ts:79` 将原始触发输入加入真实 runControlChannel 行为测试，验证返回 protocolError、不触发 onWelcome。
- 前轮的平台接缝、日志唯一写入者等闭合保持；本轮未见新的相关规范违反。

**全票已知限制仍未关闭：** 票 43 第 116 行记录旧 Tauri 胶水与 React 组件的 CRAP ≥ 10 尚未满足、未获豁免。当前改动函数均达标的记录不等于整票满足全部 ub-mode 要求。此项是已经披露的遗留指标缺口，不重复包装成新代码 finding。

## 验证边界与候选状态

- 复用交付记录中的最终 pnpm check 退出码 0、51 个测试（宿主29、平台7、协议3、Gateway5、UI7）、3 轮相关重复以及 Tauri 启动/退出/重启证据。
- 本轮没有重跑测试、没有新建进程组或注入实机故障。完成源码/回归用例核对、git diff --check、固定快照与工作区哈希核对。
- stderr/IPC 的 token 检查依然是相同 Debug/serde 输出格式的断言，不表述为本轮实际抓取了宿主 stderr 或 Tauri IPC。
- 先前“未覆盖分支所以变异等价”的错误表述已更正，错误路径已有回归；未把它继续列为缺口。
- 未修改产品源码、票据、父规格、Git index 或分支，未提交、推送或写 GitHub；本记录仅存临时评审目录。
- 本次确认剩余 3 项代码问题闭合，不自动关闭票 43，不表示 P0 或完整 macOS V1 验收通过。

汇总：Spec 本轮 0 项，原问题均闭合、无新增实质问题；Standards 本轮新增 0 项，原 T1 闭合，主要遗留为已披露且未豁免的 CRAP 指标缺口。
