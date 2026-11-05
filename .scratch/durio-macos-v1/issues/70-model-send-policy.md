# 70：配置变更、重试与发送边界生效

ID: 70
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-05 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-70-model-send-policy，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 59, 69
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-05（认领实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 落实参数来源、轮换、停用及撤权；逻辑请求关联各次尝试，未知效果不重发，次数和 deadline 不重置。

**Blocked by:** [59：撤销授权与停止进程树](59-revoke-and-stop-tree.md)、[69：持久配置模型服务与 Keychain 凭证](69-model-settings-keychain.md)。

## Acceptance criteria

- [ ] 普通地址、模型与参数规则修订供后续 Run 使用，在途 Binding 保持原选择；实际发送参数、转换／限制和规则版本可追溯，不用 P0 固定 SDK 描述冒充已验证能力。
- [ ] 凭证轮换在下一实际发送使用有效版本；停用阻止旧 Run 后续发送及重试，撤权同时收束相关执行，删除配置保留历史和待处理依赖。
- [ ] 配置状态、授权及 SDK 缓存都在最终发送边界重验，与停止／撤销一致；失败不换秘密、账号、模型或服务。
- [ ] 逻辑 ModelRequest 与每次 Attempt 明确关联；如启用单路径重试，只限明确未执行或有适用幂等保障，SDK 内部重试纳入共享次数与 deadline。
- [ ] 部分流、未知效果、鉴权或参数错误不自动完整重发；终态缺失记失败，已知结果、首个失败、采集缺口和 usage 缺失保持原意。
- [ ] 通过假上游验证配置冻结、下一次发送轮换、停用旧 Run、取消／发送交错及重试边界；不依赖反复真实模型调用制造故障。

## Scope and verification

固定单模型／单路径，不建设 fallback、路由或模型排名。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 15](15-model-services.md)、[票 11](11-trace-and-usage.md)、[票 8](08-security-boundaries.md)、[票 10](10-execution-lifecycle.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-04：票 59 交接（协调者登记）：Provider 停用／撤权判定可加在中继 `begin` 的端点锁内，与停止、撤销同一最终发送边界；`halted` 依次看 Provider 取消 → `not_running` → 已撤销来源。
- 2026-11-05：票 69 交接（协调者登记）：接口见票 69 Delivery record「给票 70 的接口」。设置是追加式修订，`revision` 可作 Binding 冻结的配置版本；凭证当前在启动时由 `model_service::select` 读取一次，需移到发送边界按 Binding 记录的引用名重读（`ModelSources.credentials: Arc<dyn CredentialStore>`）；`ProviderBinding.credential_source` 目前是文本。钥匙串接缝已有 `add_else_update`、`open_login_keychain` 注入点；真实钥匙串不在本票授权内，只用合成凭证库与假上游。
- 2026-11-05：前置 59、69 已关闭，认领实施；本票分支 `codex/p1-70-model-send-policy`。未推送、未写 GitHub。
