# 48／49 整合独立 Spec 评审

结论：本轮新增发现 **0**；(a) 缺失／部分实现 0，(b) 未经要求的扩围 0，(c) 错误实现 0。固定候选 `495c27f0c1381e58febd4f5a1426d4178891d503`；两父 `1450807e15a7456135d067c8da3950bfccb99e9a`／`6b505dc56f1689fc3a6f9d318eda68c649bc262a`，基线 `4baa82412797321b0add237dc810fd04f10f364b`。复用两票既有独立 Spec 复审及随后接受记录，未读取本轮另一 reviewer 的结论。

- **启动保护保持。** 票 48:28–32 要求快照、历史保留、失败阻断与诊断回读；`apps/desktop/src-tauri/src/store/startup.rs:28–74,104–137,214–229` 保留升级前保护、Passed 状态及整批迁移事务；`apps/desktop/src-tauri/src/host.rs:87–110` 在 Workbench／Gateway／监督器之前返回 Blocked；`apps/desktop/src/App.tsx:50–61` 仍只在 ready 后装载工作台。schema 由迁移数导出为 10，未回退为 7。
- **Workspace 组合保持。** 票 49:25–29、父 47:94 的登记／复用／拒绝／历史契约对应 `apps/desktop/src-tauri/src/store.rs:263–305,332–381`、`apps/desktop/src-tauri/src/workspace.rs:215–284`、`apps/desktop/src-tauri/src/main.rs:39–81` 及 `apps/desktop/src-tauri/src/run_manager.rs:302,367–382`。版本 10 新身份与旧记录缺失保持；用户已接受的 v7/v8/v9 AC2 例外按票 49:230–240 复用，不重新列为未决。票 48 的既有关闭和票 49 的 open 均保留。
- **新增夹具适配合理。** `apps/desktop/src-tauri/src/store/startup/tests.rs:50–64` 将后续迁移置于事务，匹配生产延迟外键边界；`:901–910` 固定损坏版本字段，保留原负数诊断断言。非 `.scratch` 的 27 个变更文件中，26 个与相应父提交或独立三方自动合并逐字节一致；唯一额外差异即上述夹具，产品逻辑无额外改动。
- **检查可复用。** 独立核对 98 输入前后／当前／候选一致，原始 plan/stdout/stderr 哈希一致；hook 明确 exit 0，原始输出为 218 Rust＋113 Node＝331 passed。`SOURCE_CHANGED` 原样保留：命令 `git commit` 改变 HEAD，触发 `scripts/agent-checks/evidence.mjs:236` 的身份比较；本结论是补充适用性审计，不改写 receipt。首次 hook 失败、6 项 fixture RED、19/1 中间失败及最终 20 passed 均保留。

边界：本评审只读源仓，仅写独有 `/tmp`，未运行产品测试、镜像或桌面。331 项不包含显式 ignored 镜像；当前 TCC／原生行为及整票用户验收未因此通过，旧截图仍只属于旧构建。已披露的卷身份碰撞、对象号复用及文件系统／SQLite 非原子边界不扩大为本次用户接受。父票 47 原字节不变。

Spec 总计：新增发现 0；无新增产品阻塞；票 49 仍待整票用户验收。

独立审计：`identity.json`、`merge-audit.json`、`evidence-audit.json`、`history-preservation-audit.json`。票 48 的 477 份归档与票 49 的 633 份归档，以及各自票据正文，均与对应父提交完全一致。
