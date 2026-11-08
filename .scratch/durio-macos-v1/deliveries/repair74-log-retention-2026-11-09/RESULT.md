# 74 · 日志按记录时间保留与维护权

分支 `codex/p1-repair74-log-retention-scope`，起点 `69d4f50b`（不含 69 修复 `5bdf4c00`，由 merger 合入最新 INT）。WIP 测试先固定为 `9d456f76`（`--no-verify`，见 ACTIONS），产品修复为其后的普通 hook 提交。

错误前提：「整文件 mtime 可代替记录时间，只有 Ready 才有数据区维护权」。实际维护者是持有数据区的两类启动：Ready 与持锁 Blocked；未取得数据区的失败没有维护权。

## 产品行为

- `Host::start_in_account` 入口（Ready 与 Blocked 共同经过）先同步清理 host／gateway／supervisor 三类日志一次，再启动只持弱引用的每小时周期。隔离降级（控制 socket 失败、监督器从未启动）与 SchemaTooNew 等 Blocked 不再等 1 小时，也不创建未启动进程的日志文件。无锁失败不经过此入口，不读写旧持有者归档。
- 每个文件：mtime 超过七天整文件删除（mtime 是其中所有行写入时间的上限）；否则逐行复用导出的 `at`／`ts` 解析，只删早于七天的行（恰好七天保留）。读不出时间的行以文件 mtime 为上限：文件七天内就保留，这是明确限制。
- 只有存在过期行时才在日志写锁内以 `<文件>.retain`（0600、`O_NOFOLLOW`、`create_new`）暂存、fsync、保留原 mtime 后 rename 替换；崩溃留下的暂存先移除。符号链接／非普通文件报错且不跟随、不删除；暂存失败时原文件不变。
- `prepare` 与 append 轮转不再扫描保留期；append 仍按 10 MB 轮转、每进程 ≤10 文件（`log.9` 在轮转时移出）。三天导出与脱敏路径不变，只共用 `open_read`／`timed_record`。

## 验证（`.scratch/checks/repair74-20261109/`）

- RED `red-1`：三项 Host 回归 `TEST_FAILED`，原因分别为降级启动后 supervisor 旧归档仍在、Blocked `(false,false)`、运行中活动日志与混合归档旧行未清。编译成功、非超时。
- 正控 `control-before`：无锁转发不改旧 owner 归档内容与 mtime，修复前 PASS。
- GREEN `green-1`：10/10，含三项 Host、正控、改名后的轮转用例和 5 项导出用例。
- `gateway::tests::a_child_log_rolls_at_ten_megabytes_and_prunes_archives_older_than_a_week` 改为 `..._keeps_at_most_ten_files`：旧断言实际由轮转移出 `log.9` 满足，按年龄的保留现由 Host 用例证明。
- Mutator（`mutator/round1.txt`，修复后、新单测前的克隆）：14 KILLED／5 SURVIVED。存活 `31 + -> -`（首个周期立即执行，入口已清理，等价）、`209 > -> >=`（纳秒相等边界，等价）、`216 0 -> 1`（1970+7 天前不可达的回退，等价）、`217 < -> <=`、`252 false -> true`。后两项以新增 `diagnostics::tests` 两个单测处理；手工变异 `manual-mutants/` 经 `check:evidence compare` 5/5 KILLED（边界、未变不重写、0600、保留 mtime、陈旧暂存）。
- CRAP（定向 LLVM 覆盖，`crapper-final.txt`）：`prune_file` 拆分前 CC 16（`crapper-before-split.txt`），拆为 `prune_file` 6.0／`prune_open` 9.0／`stage_recent` 6.0，`scan_lines` 5.0，`maintain_retention` 2.0，`retain_recent` 3.0，`prune` 4.0。`Host::start_in_account` 本树实测 CC 8、覆盖 97.0%、CRAP 8.0：「继承 CC 12」来自 `c1d5e72d` 版，`4b4e0db9` 移出 `fail_run_startup` 后已是 8，本组未增分支。未变更的既有 `RollingLog::write` CC 11 未处理。拆分是结构调整，变异证据针对拆分前字节，拆分后由 `llvm-cov-2.log` 28 项通过及普通 hook 复验。
- Dryer 0.8：无候选（`dryer.txt`）。
- 普通 hook：第 4 次 PASS，产品提交 `43b1621dcfde40bba19cd43259d0a9098935b6ae`；Rust 1089／0／26 ignored，前端 419、Gateway 48、夹具 136。前三次失败（共享 target 产物污染、缺 Codex sidecar、dscl 瞬时错误）原样保留，见 ACTIONS。

未做原生核验；74 仍需最终候选上的原生正常启动／无锁失败诊断与受影响复审。
