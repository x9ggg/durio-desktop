# 61 修复计划

起点：clean `99edfcf906edec5732c31428c414ce54d534ae72`，产品 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`。原测量 RED 在上级目录，新的永久回归须在产品编辑前实际 RED。

1. 将现有“门控无法落库”回归从手工宿主请求提升为真实 Manager → Gateway → Pi → host write：临时库只拒绝 `buffer_decision INSERT`，有限 gated-write 输入与未保存草稿。复用 57 的 owned PID/start 观察与现有派发接缝，正常 Fx shutdown 后完成独立资源 proof，业务断言随后检查原 gap、零派发/副作用/后续请求、NotStarted 与结束时间。
2. 用同一真实文件步骤核对结果与 gap 均无法落库：共享错误 helper 的已测不变量沿用，新增 caller 的逐步结束事务不能伪造 ToolCall 或 tool_step 的成功、结束时间、输出或解除未知。
3. 只把 `buffer_gate` 错误出口改为共享 `not_started_for_gap`。原 r29 字节被删除归并，诚实记 retired，不计 K。保持原始错误。
4. 按协调者独占窗口取得 exact RED → 最小实现 → 相关 GREEN，随后本票 CRAP <10、dryer ≥0.8 消除、真实 mutator 单点/新 caller 作用域测量。保留首失败、INVALID、SURVIVED、raw 与来源绑定；禁止把编译/超时/资源失败算 K。
5. 同步最新 INT，正常代码 commit hook 仅一次完整 `pnpm check`；普通 subprocess 保存 raw/退出、HEAD/index/source 前后身份，不用 check:evidence 包裹 git commit。归档本地提交，交 fresh merger；不自关 61、不写 INT/47/76、不推送/主线/GitHub。

私有运行时从 57 已冻结 runtime 实际逐 SHA/链接/metadata 核对后 APFS clone；修复自有 shim/协议链接，必要时只在自有树 offline/frozen/ignore-scripts 安装。Node `26.13.0`，`PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`；不共享安装、不改宿主工具链。仅使用本轮已授权临时合成 HTTPS 信任；不触碰真实 Provider/Keychain、系统信任、签名、TCC 或默认开发数据。
