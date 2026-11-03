# 69：持久配置模型服务与 Keychain 凭证

ID: 69
Type: task
Status: ready-for-agent
State: open
Assignee: Claude Code 本地会话（2026-11-03 起由 P1 剩余票协调者派发 implementer 子 agent；分支 codex/p1-69-model-settings-keychain，自集成分支 codex/p1-remaining 认领提交起）
Blocked by: 48, 49
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03（认领，开始实施）

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 完成单路径服务设置和命名凭证引用，支持双击启动后的配置读取，秘密仅由宿主解析。

**Blocked by:** [48：升级数据前自动快照](48-upgrade-snapshot.md)、[49：打开目录进入工作台](49-open-workspace.md)。

## Acceptance criteria

- [ ] 用户配置 OpenDesign Responses 的非秘密地址、model ID 和必要参数／命名凭证引用，保存后重开应用可读取，显示实际选用配置及可用／缺失状态。
- [ ] 凭证通过登录钥匙串平台接缝由宿主解析并注入，界面可查询状态、日志与 Trace 不暴露明文；Gateway、监督器和项目进程不获得真实秘密。
- [ ] 配置缺失、凭证读取拒绝、Keychain 不可用或敏感配置被拒时给出可诊断状态，不回落到别的凭证、账号或服务。
- [ ] 保留 P0 环境引用作为明确开发接缝，但它不能替代双击构建的设置与稳定 Keychain 验收；配置或引用变更不改写历史来源。
- [ ] 通过平台接缝与合成凭证验证保存、读取、缺失和拒绝；实际 Keychain 操作按对应授权进行，签名重建前后稳定性由 74 验证。

## Scope and verification

只交付 P1 单路径模型设置，不扩展多服务目录、账户管理或自动路由。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 15](15-model-services.md)、[票 21](21-macos-deployment.md)、[票 8](08-security-boundaries.md)、[票 19](19-storage.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：P1 剩余票 50–76 授权下认领实施；集成分支 `codex/p1-remaining`，本票分支 `codex/p1-69-model-settings-keychain`。真实 Keychain 操作须另行授权，先交付代码、合成测试与验证计划。未推送、未写 GitHub，父票 47 不改。
