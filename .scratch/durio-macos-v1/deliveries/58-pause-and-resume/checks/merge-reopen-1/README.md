# 票 58 重开修复：合并核验

2026-11-06，在票树 `codex/p1-fix-58-sweep` 将集成分支 `59bef0148fc3189129a661533e177ef9785439c9` 并入票头 `1072151cf520dcd6069be1436269266369943423`，生成合并提交 **`db68dea6f196ee8501b1593f750114a290c41033`**。两树预检均干净，见 [preflight.json](preflight.json)。没有文本冲突，没有改写历史；主题 README／SYNC 与其他责任票按集成分支原文并入，没有另行编辑。

合并增加的产品检查输入仅为集成侧票 50 的 `editor/tests.rs`。票 58 的生产源码、测试与存储源码仍与修复候选逐字相同，迁移与协议字节也未改变，见 [merge-source-check.json](merge-source-check.json)。本票既有迁移仍为第 **20** 条（索引 19）；当前总计 33 条，本轮没有新增或移动迁移。

## 检查

- [定向计划](focused.plan.json) 覆盖暂停、暂停存储和编辑器：**58 passed、2 ignored，11 个 expectedTests 全部命中，PASS**，见 [receipt](focused/receipt.json)。使用假上游、合成凭证、临时 AppDataArea／Workspace、固定 Pi SDK 与本票自有 target，`RUST_TEST_THREADS=8`。
- 合并提交正常触发 pre-commit 的 **`pnpm check` PASS**，未绕过 hook；协议、格式、文档、类型、clippy 及 workspace 测试均通过。前端 320、Gateway 48、脚本 106；desktop Rust 693 passed／15 ignored，其余 Rust workspace 检查通过。原始输出保存在 [pre-commit.txt](pre-commit.txt)，暂存树为 `c8ad8427e5ff7a840fe08b4193d3f0eb456e872d`。
- 生产行为未变，继续复用原交付的原生观察及仍适用的自动证据。本轮没有重新运行原生观察或 Tier A；忽略项不算本轮通过。

## 10 个争议变异

对原始产物重新执行 `check:evidence compare`，得到 **9 KILLED、1 SURVIVED**，见 [comparisons.json](comparisons.json)。这是复核既有实际运行的产物，没有冒称在合并候选重新运行全部变异。

另从当前合并源码逐项重建声明变异并核对输入 SHA-256：10 项均与原记录的变异前后哈希一致，见 [mutation-source-audit.json](mutation-source-audit.json)。旧基线输入与合并树只有票 50 编辑器测试的差异；暂停实现、夹具及依赖字节仍适用，并已通过上述合并后定向检查。

9 个 KILLED 分别由二次暂停仍在途、无效幂等键、128 字节可受理边界、运行中 Run 不能被当作已结束、等待 Future 的 Ready／Pending 以及 watcher 终止断言观察到。比较的失败诊断均属于报告中的同一个 `killedBy`；`live-is-ended` 采用原 `-2` 比较的真实入口拒绝诊断，不拿其他夹具等待失败或外层超时追认。

## 保留的诊断覆盖残余

`store/pauses.rs:52` 的 `StatementChangedRows(0 → 1)` 仍为 **SURVIVED**。两种值都从同一个回执冲突分支返回 Err，事务回滚；原回执、每 Run 暂停唯一性与拒绝冲突均由同一个存储用例在基线、变异和合并后检查中保持。

当前唯一生产 `begin_pause` 调用在 `try_pause`：同一核心库 MutexGuard 内先经 `earlier_pause → receipted` 返回原暂停或拒绝同键异内容，随后才调用 `begin_pause`；该 guard 持有期间没有另一宿主调用插入同键的窗口。因此当前用户暂停路径不观察这个新增的错误数字行为；不据此新增一个用户验收行为缺口。直接 CoreStore 调用者仍能观察不同 Err 数字与显示字符串，不能宣称对未来调用者普遍等价。质量盘点仍单列 **1 个未杀死的诊断数值差异**，不声称全杀；票保持 open，留协调者裁定契约边界。

调用及事务证据沿用 [store-conflict-scope.txt](../../reopen-2026-11-06/checks/store-conflict-scope.txt)，本轮已重新搜索所有 `begin_pause` 调用点并核对上述源码；存储及暂停文件字节见合并源码核对。

## 本树收尾

hook 前本树孤儿为 0；hook 后只发现 `crates/platform` 内 PID 77810 的 `sleep 60`。再次核对 PID／PPID／启动时间／命令／cwd 后，仅向该正 PID 发送 TERM，复查该进程不再持有本树 cwd，见 [orphan-cleanup.json](orphan-cleanup.json)。未用进程组信号、pkill 或 SIGKILL，未操作 `durio-probe.sh` 或其他树进程。

原始 stdout／stderr 与比较产物保留原字节。没有默认开发数据、真实模型、Keychain、签名或 TCC 操作；不推远端，不合主线，不删除工作树或分支。
