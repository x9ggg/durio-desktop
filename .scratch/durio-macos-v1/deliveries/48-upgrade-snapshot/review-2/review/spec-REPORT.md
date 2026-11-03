# 票 48 修复独立 Spec 复审

候选：4baa82412797321b0add237dc810fd04f10f364b → b277a814ada68a4d2e5febeb3f44b8165c5bb223（代码 3de03a83）。只读评审，主工作树始终干净。

## SPEC48-R2-01 · P2 · R2 相邻分支仍丢已完成核对

规格：`.scratch/durio-macos-v1/issues/48-upgrade-snapshot.md:27`「可见诊断说明实际完成到哪一步」；`:28`「异常退出标记与完整性核对可回读」。

位置：`apps/desktop/src-tauri/src/store/startup.rs:32-34,124-134`（本轮新增 WriteOpenFailed 在 :57-62 继续投影该错误值）；`apps/desktop/src/startupView.ts:68-80`。

- 异常退出后打开已有空库（user_version=0，无 schema 对象）且文件只读：inspect 实际执行 quick_check 并通过，但 `.then_some(Existing)` 返回 None，open 把 integrity 重置为 NotRun。真实返回 `WriteOpenFailed{integrity:NotRun,from:0,snapshot:null}`；真实 viewStartup 同屏输出「上次未正常退出」和「上次正常退出，未执行」。`empty-readonly.json`、`empty-readonly-view.json`。
- 异常退出且完整库的 user_version=-1：quick_check 为 ok，读取为 u32 确定性失败 `Integer -1 out of range at index 0`，映射 Unreadable 丢 Passed；界面为「无法读取核心库，未能核对」。`negative-version.json`、`negative-version-view.json`。这无需瞬时 I/O 故障，推翻票 :104 的“无法诚实触发”依据。

两者归同一个 R2 未闭合问题：inspect 的空值/失败结果不能保留已完成步骤。未观察到越过启动门控或数据损失；两份核心库前后字节一致。修复应保留 inspect 已完成进度，不必扩大恢复功能。

## 其余与验证边界

R1 的原子替换及稳定锁文件、四组合中断证据可复用；未发现具体残余缺陷。R3 对照原图满足要求，原截图/desktop 证据在提交范围内无变更。父票 47 字节一致，票 48 open；未发现扩围。

最终 pnpm check 的 76 份输入和原产物摘要与候选一致，PASS/260 项可复用。探针离线编译固定源码副本，全部依赖版本已在仓库 Cargo.lock 中；使用两条合成迁移（目标 v2），故障发生在执行迁移前，未运行完整 Host/桌面。无主源码改动、真实数据区、凭证、Keychain 或模型访问，未重跑全套。

Spec：1 项 P2；最严重为已通过核对被误报未执行。范围外行为：0。
