# 票 58 重开复核日志

- 2026-11-06：从 `d134ef5a42848a6039c53e3ab2b55379db1b14b9` 创建独占树 `codex/p1-fix-58-sweep`，初始工作区干净。APFS clone 复用 sidecars／target，按锁文件安装依赖；磁盘约 9.1 GiB 可用。
- 读取项目约定、父票 47、票 58、领域决议及 `ub-mode`／`tdd`；采用冻结提交 `70c82114` 的票 58 盘点（旧完整批次：6 存活、4 个超时标签）。超时／编译错误不算有效 RED 或 KILLED。
- 本轮全部为隔离自动测试，不打开原生产品或默认开发数据区，不访问真实凭证／模型／签名／TCC。父协调者确认既有受控测试可对自己创建且可核验身份的测试进程制造故障；孤儿清理仅按已核实 PID 发送 TERM。
- 先补真实 `pause_run` 请求的空键、129 字节键、128 字节上限与幂等重试覆盖。现实现的校验已正确，本轮只补测试，不追认新的产品 RED；历史真实 RED、失败与无效证据均保留。
- 扩展既有暂停中批准用例：通过监督器握手闸门固定“已离开旧边界但尚未派发”，第二次暂停必须显示正在暂停。补真实 Run／ToolCall 的 Future poll 等待契约，以及仅 `cfg(test)` 的原 watcher Future 接缝；不改生产行为。
- `green-focused-1` 5/5 PASS（含首次编译约 70 s），随后顺序手工施加冻结批次的 10 个位点，每次保存原字节恢复并 touch。`Parked::drop` 的变异由实际握手在途却显示 Paused 的断言杀死；键逻辑及最大长度变异均由入口行为杀死。
- `live-is-ended` 首次比较 INVALID：预写诊断为“live unpaused step”，实际变异在进入工具等待前已把活 Run 当结束。保留失败及首次比较，依据同一 `pause_keys` 目标里“Run 已结束，不能暂停”的直接拒绝诊断另存 `live-is-ended-2` 比较，KILLED；没有重新运行或用夹具等待失败追认杀死。
- `pause-holds-or`／`wait-inverted` 由单次 poll 的 Ready/Pending 断言有效杀死，均不是外层超时。测试内部为收束资源而运行的既有故障路径按原授权保留；本轮未发手工清理信号。
- 10 个位点复核最终为 9 KILLED／1 SURVIVED：两个 watcher 终止位点均由单次 poll 有效杀死；存储错误行数 `0 → 1` 保持拒绝／回滚，保留诊断差异，不以没有产品要求的数字断言制造 KILLED。原始 summary 中的首次 INVALID 保留，最终摘要另外写入 `manual-final-summary.json`。
- 恢复所有变异后 `green-restored` 5/5 PASS，源字节审计确认生产源码只多出 `cfg(test)` 接缝，其余逐字不变。运行 crapper 复杂度扫描（CC 最高 9、CRAP N/A），复用未改生产实现的旧覆盖指标；dryer 阈值 0.8 无重复；mutator 本轮扫描位点，实际结论取手工比较，不重跑旧整批。
- 代码以 `5159b4ec146e887dbe67306b213e8e0fedd4330b` 本地提交，暂存树 `acbc7161315ab0a0885059bc1ac16dbaf1bfdb57`。pre-commit `pnpm check` PASS（`RUST_TEST_THREADS=8`；desktop Rust 688 PASS／15 ignored，前端 320、Gateway 48、脚本 106；其余 workspace 检查通过）。没有签名／冒名 coauthor、推送或主线合并。
- hook 后收尾仅发现本树 `crates/platform` cwd 下的孤儿 sleep PID 10337；复核同 PID／PPID=1／启动时间／cwd 后发送 TERM，复查本树孤儿为 0。记录在 `orphans-after-hook.json`；没有组信号、pkill、SIGKILL 或 `durio-probe.sh` 操作。
- 更新责任票的本轮验收证据与剩余诊断边界，State 保持 open、Assignee 保留；不改主题 README／SYNC／其他票或父票 47。原生没有重跑，旧原生及 Tier A 限制继续保留。
- 归档提交 `978ca1f3` 的文档 hook PASS。对全部新增材料运行 `git diff --cached --check` 时，只在原始 cargo stdout 的尾空行与嵌套 `mutant.diff` 的上下文空白上报告 whitespace；保留原字节，不改写证据。排除这两类原始产物后复核作者改动，diff check PASS。
