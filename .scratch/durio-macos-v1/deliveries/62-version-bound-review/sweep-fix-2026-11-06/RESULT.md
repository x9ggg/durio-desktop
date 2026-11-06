# 票 62：修正口径补测与恢复后的交付结果

本票全部 30 个 Rust 归属位点形成 **29 个有效 KILLED、1 个 INVALID、0 存活**；两个原存活已补正常宿主入口回归。最终代码提交 `219485b3b93733239a16f8b94e018c548fe9f037`，父提交为原暂停 HEAD `0739be73e6ad2529ddca60a852e1d3b84aa316ff` 和指定集成 `ce9b7fcb4c67d29f9a2abe9935ef225fd44b1710`。State 保持 open，等待协调者/独立 merger 整合核对；未推送、未合并主线或写远端。

## 本票变更

只在 `apps/desktop/src-tauri/src/review/tests.rs` 新增两个回归：

- `an_acceptance_requires_one_file_or_a_nonempty_batch` 经 `Review::accept` 拒绝空 Batch、空 File、File 范围多文件请求；不落接受记录、全部保持待审阅。
- `a_five_mib_text_still_has_an_inline_diff_but_one_more_byte_does_not` 经 `Review::diff` 核对真实批次：5 MiB ASCII 基线及 5 MiB 多字节 UTF-8 当前内容仍显示完整文本；再增加一个字节后保留版本并返回 `TooLarge`。

修正的是覆盖缺口，原产品边界条件正确；没有新增生产行为、迁移、协议或共享接口。两个真实坏操作符的首次失败、通过基线与 canonical compare 见 [boundary-manual](checks/boundary-manual/)，均有效 KILLED；不追认为历史实现的 TDD。首次误用 `--lib` 的 COMPILE_ERROR 原样保留，不算 RED。

## 30 点分类与证据

| 文件 | 位点 | 有效 KILLED | INVALID | 证据 |
| --- | --- | --- | --- | --- |
| `review.rs` | 20 | 20 | 0 | 冻结复用18点；两个原存活本次手工compare |
| `store/review.rs` | 8 | 8 | 0 | 修正口径逐点续跑；65/187首尾手工抽样 |
| `store/batches.rs` | 1 | 1 | 0 | 320历史工具K以本次手工compare补成有效K |
| `run_manager.rs` | 1 | 0 | 1 | 441的self.0→self.1触发E0609，零测试；canonical INVALID |

[final-site-results.json](checks/final-site-results.json) 列出全部30点；[remaining-actual-results.json](checks/remaining-actual-results.json) 逐个绑定 diff、原始输出哈希、失败用例与结束状态。29个有效K中18个复用冻结结果，11个本次取得；没有超时或零命中冒充杀死。三个历史首/中/尾样本在 [reused-samples](checks/reused-samples/) 用原始回执重新 compare 仍 KILLED，未重复测试。其余本次手工抽样见 [remaining-manual](checks/remaining-manual/)。

Rust mutator 原算法、`--timeout-factor 60 --max-workers 1`、本树绝对热 `CARGO_TARGET_DIR=<worktree>/target`、`CARGO_INCREMENTAL=0`；只运行 Review/Restore/批次合成范围，不把无限fork夹具带入变异。监督器仅对核实身份逐PID TERM，不调用旧 cap/cap2、组信号或KILL清理。[crapper-tests.txt](checks/crapper-tests.txt) 对两个新增函数在保守 Cov=0% 时为6和2，均<10；[dryer-tests.txt](checks/dryer-tests.txt) 阈值0.8无重复候选。测试blob逐字节未变，这两项确定性结果继续适用；没有声称新LLVM覆盖率或重跑旧指标。

## 首失败、恢复与最终 hook

[code-hook-attempt1.txt](checks/code-hook-attempt1.txt) 的完整首失败保留：desktop 702通过、1失败、16忽略；Gateway实际 `(OnTerminate, Unconfirmed(PermissionDenied))`，期望 `(OnTerminate, AfterKill)`。没有刷绿、跳过hook或把它归为偶发。协调者交独立票59实现者修复真正Gateway shutdown及共享消费者，并整合到 `ce9b7fcb4c67d29f9a2abe9935ef225fd44b1710`；其原始RED和安全夹具证据在票59交付目录。

续做前核对原HEAD、index tree `17cef937764487c31f7bb30ddce6bb9ba290aea9`、测试blob `c1e81b0a9ebc45da3423c34be15184af0606dd49` 和全部122份冻结产物均匹配。精确patch及两版原字节保存在 [resume-backup](checks/resume-backup/)；仅还原识别的测试文件后 `--no-ff --no-commit` 并入集成，再精确恢复测试，无冲突。原122份产物保持原字节，历史暂停材料见 [REPORT](REPORT.md)、[paused-state](checks/paused-state.json)。

[resume-input-applicability.json](checks/resume-input-applicability.json) 核对四个变异生产文件及锁文件与暂停时逐字节一致；依赖变化限Gateway/监督器及安全夹具，不改变29个有效K所依赖的Review/Restore/CoreStore断言，tuple字段点仍无效。不重复仍适用的29点原始变异。

[code-hook-attempt2.txt](checks/code-hook-attempt2.txt) 为新集成加本票补测共用的一次正常完整 `pnpm check`：协议一致性、格式、文档、TypeScript、clippy、前端与脚本夹具、Rust workspace全部通过。Desktop **714通过、0失败、16忽略**；desktop前端320、Gateway48、脚本夹具106全部通过，平台lib32与监督器native28通过。两项新Review回归、此前失败的Gateway目标及两项批次端到端入口均PASS。

[code-commit-result.json](checks/code-commit-result.json) 证明实际代码提交树等于被检暂存树 `1fa64f2a03af2e7b531636a1310094bde9d12d1b`；相对指定集成唯一产品差异是上述测试文件。最终代码提交保留两父来历，没有人为多跑同输入全检查。

## 验收与边界

| 原验收项 | 当前自动证据与本次补强 |
| --- | --- |
| 1 批次真实改动与基线Diff | 原Review/批次端到端用例本次完整hook通过；新增5MiB文本边界 |
| 2 逐文件/整批接受及过时拒绝 | 原版本/过时/整批原子用例本次通过；新增非法请求形状回归 |
| 3 保存/外部变化/恢复使旧接受失效 | 既有Review/Restore/Editor入口本次完整hook通过，历史来源限制保留 |
| 4 接受独立表达、hunk导航、非Git语义 | 既有宿主/前端用例通过；原生Monaco证据仍限原交付构建 |
| 5 受限shell审阅/接受及混合来源 | 两个既有批次端到端入口本次通过；历史原生走查保留，未续做原生产品 |

收尾盘点曾发现本树 `crates/platform` cwd下一个PPID1 `sleep 60`（PID39705）；逐PID重核启动时间、命令与cwd一致后仅发送TERM，确认已退出，见 [cleanup](checks/owned-process-cleanup-resumed-hook.json)。[最终盘点](checks/owned-processes-final.json) 的970个PPID1记录/651个可见cwd中无本树记录，PS可执行路径也无匹配；不可读cwd不作全机已消失结论。没有组信号或KILL清理。

未运行原生产品或真实默认数据区、真实模型、Keychain/凭证、签名/TCC；没有改动 `durio-probe.sh`，没有读取53别树临时实现。原生/人工/TierA与真实Provider证据不由本轮合成补测替代。票63的同毫秒分支由其负责；62保持open。相对指定集成可能冲突的本票文件只有 `review/tests.rs`、票62记录和本交付目录。
