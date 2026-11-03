# 票 48 review-2：独立 Standards 复审

候选范围：4baa82412797321b0add237dc810fd04f10f364b → b277a814ada68a4d2e5febeb3f44b8165c5bb223；代码 3de03a83a8a2dfaf042ef8a1b8a0533476be7e12。
只读复审；未修改仓库、提交、推送或写 GitHub。探针全部为本目录的冻结源码与临时合成库，无真实应用数据、凭证、Keychain 或模型调用。

## 可证缺陷：STD48-R2-01（P2）

位置：`apps/desktop/src-tauri/src/store/startup.rs:124-129`，影响 `apps/desktop/src/startupView.ts:68-69`；交付说明 `.scratch/durio-macos-v1/issues/48-upgrade-snapshot.md:104` 的“需要刚通过全量页核对后立即出现读错误，无法诚实触发”不成立。

标准：`/Users/nineofour/.codex/skills/ub-mode/SKILL.md:92-96` 的 Fix Root Causes；本次明确要求 R2 检查相邻同根因分支；票 48 验收第 3 条要求“可见诊断说明实际完成到哪一步”。这是 R2 的相邻残留，非新引入的回归，纳入本次明确检查范围。

现象：`inspect` 先执行 quick_check，通过后取 `user_version` 为 u32。负版本的转换错误由同一个 `Unreadable` 闭包处理，已通过的完整性结果丢失。UI 因而把完整性核对标为 `notReached`／“无法读取核心库，未能核对”。

确定性复现：使用候选本身的 7 条 MIGRATIONS 与 P0_ROWS 建立 v7 P0 库；仅翻转 SQLite 文件头 user_version 的最高位（字节 60 的 0x80）。库中的 Workspace `/ws`、Run 输出 `reply` 保留；quick_check=`ok`，版本变为 -2147483641。通过真实 AppDataArea 先取得再放弃形成异常退出，下一次经未改动的 startup::open 得到 `Unreadable { Integer -2147483641 out of range at index 0 }`，经未改动 viewStartup 投影即出现上述错误步骤。没有注入 I/O 错误或替换被测方法。更简单的 PRAGMA user_version=-1 合成库得到同样结果。

影响边界：坏版本库仍正确阻止启动，原库字节不变，没有迁移与快照；问题是已完成步骤的诊断失真。此损坏头部不会由正常 Durio 迁移生成，但属于启动损坏诊断输入；不声称普通健康库会遇到该问题。建议保留已完成 integrity 结果，在版本读取或验证失败时单独表示该阶段失败，并补此行为回归，更新 line 104 的限制说明。

## 其他结论

- R1：原子标记文件与永不替换的锁文件分开，锁仍覆盖标记读取与替换。既有 RED 的四种中断组合确实失去异常事实；修复 GREEN、单实例排他、正常退出、被阻止退出与手工变异证据适用。未发现具体残留缺陷。目录同步／rename 未注入及 OS 崩溃／断电不保证仍是已披露限制。
- 旧 durio.lock 标记：读取 P0 起点 a2672fa7 确认其仅加锁、不写 PID；旧格式仅来自本票未发布的中间开发候选。就本轮 P0 数据升级与已授权范围，不据此新增兼容缺陷；限制已明确披露。
- R2：可写打开失败本身已正确携带 integrity/from/to/snapshot 并阻止依赖启动。当前唯一发现是上面的前置版本转换失败分支。
- R3：直接查看原 48-01 图，修改后的图注与可见内容一致。3 张截图 SHA-256 与记录一致；screenshots/、desktop/ 在 review-2 范围无变化。
- 最终 pnpm check 的 76 份 inputs/inputsAfter 与当前文件逐项哈希一致，前后稳定，plan/stdout/stderr 原字节哈希一致；复用原始 260 项 PASS。review-1 目录全部 21 份 receipt 的归档产物哈希一致，保留了失败／无效运行。CRAP 最终本轮函数最大 9；dryer 无候选；变异原始存活与后续修复均有披露，不沿用票 43 例外。
- 没有额外硬标准违规或值得新增工作的 smell 建议。`noSnapshot(bool)` 是局部二分逻辑，遵守 ub-mode 的“代码已经清楚且局部则保持”，不据此要求引入新抽象。

## 证据文件

- `metadata.json`：冻结候选与源码哈希；被测 data_area/startup/view/protocol 未改动。
- `src/main.rs`、`readback.json`、`view.json`：最小负版本复现。
- `fixture.rs`、`src/bin/p0_header.rs`、`p0-readback.json`、`p0-view.json`：真实 P0 夹具单比特头部损坏复现。
- `compile.stdout`、`compile.stderr`、`run.stdout`、`run.stderr`、`project.stdout`、`project.stderr`、`p0-run.stdout`、`p0-run.stderr`：原始编译／运行输出。
- `evidence-audit.json`：已有证据适用性及原始产物哈希核对。

探针命令：`cargo build --offline`；`./target/debug/standards48probe /tmp/durio48-standards2-_s8ys_wn`；固定 sidecar Node 执行 `project.mjs`；`cargo run --offline --bin p0_header`；固定 sidecar Node 对 p0-report 调用同一 viewStartup。所有运行退出 0，输出展示缺陷；未把它们冒充新产品测试通过或 TDD RED。

最终：Standards 1 项可证缺陷（P2），额外硬标准违规 0，optional smell 0。未执行 Spec 轴结论。
