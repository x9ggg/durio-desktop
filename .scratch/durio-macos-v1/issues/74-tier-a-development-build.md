# 74：交付可双击的 Tier A 开发构建

ID: 74
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 73
Parent: 47
Stage: P1
GitHub: none
GitHub last known: not-created
Sync: pending（仅本地发布；恢复后按真实映射同步正文、父子及阻塞关系）
Updated: 2026-11-03

父规格：[47：P1 创建并运行](47-p1-create-and-run.md)。沿用其已确认范围、领域契约、验证规则与授权边界；编号为本地编号。

**What to build:** 打包运行时及界面资产，完成启动诊断、二次启动聚焦；验证稳定签名重建后的 Keychain／TCC 行为。

**Blocked by:** [73：关窗继续与协调退出](73-window-and-quit.md)。

## Acceptance criteria

- [ ] 产出 macOS arm64／27.x 的 Tier A 开发构建，以稳定 Durio Dev 自签名和既定 .dev identifier 双击启动，使用独立开发数据区。
- [ ] 随包包含固定且校验来源的控制侧运行时、Gateway、独立监督器及 Monaco／xterm.js／字体等必要资产，资源路径不依赖开发源码目录；随包 Node 不替代项目工具链。
- [ ] 落实既定五步启动、数据区独占、二次启动聚焦、启动诊断与隔离自检降级；离线可浏览已有历史，无遥测。
- [ ] 实际构建能完成首次模型设置、工具链登记、目录打开与工作台使用；关窗继续和退出协调沿用真实生命周期，不靠开发终端维持产品活动。
- [ ] 在稳定签名重建前后实际验证 Keychain／TCC 不反复弹授权，签名、entitlements 与资源布局符合既定接缝；相关证书／凭证操作遵守当次授权。
- [ ] 记录构建、SDK／运行时、签名身份和验证对象；不把 tauri dev 或普通浏览器结果当作本票打包验收。

## Scope and verification

只交付 Tier A；不加入 Developer ID、公证、DMG、updater、Intel 或其他 Provider 准入。

验证沿用[父规格的 Testing Decisions](47-p1-create-and-run.md#testing-decisions)与[18 行验收映射](47-p1-create-and-run.md#18-行验收映射)；本票通过只证明本切片，不自动宣告整个 P1 通过。领域依据：[票 21](21-macos-deployment.md)、[票 25](25-isolation-route.md)、[票 22](22-project-workbench.md)、[票 15](15-model-services.md)。以现行决议为准，原型与旧记录不覆盖父规格的收口顺序。

## Comments

- 2026-11-03：用户确认 29 张纵向切片后，本票作为 47 的子票在本地发布；标题、范围与直接依赖沿用已确认方案。未认领、未实施、未提交、未推送或写 GitHub，父票 47 保持不变。
- 2026-11-03：票 54 交接（协调者登记）：五步启动诊断尚无「工具链核对」步骤，`StartupReport` 未改；工具链核对目前在工具链面板读取时进行。由本票的启动诊断决定如何呈现。

- 2026-11-06：协调者交接。默认开发区当前含 72 测试分支的 v33；该序号在集成分支属于 75。仅凭 user_version 不能证明 schema 相容。先在合成副本核对 72 最终迁移顺序及拒绝不兼容库的行为，保留构建依据。稳定签名包与真实数据区的启动、核验或恢复须分别绑定候选和对象取得当次授权。 事件与隔离复现见[72 原生实验记录](../deliveries/p1-coordinator/72-native-incident/README.md)。
