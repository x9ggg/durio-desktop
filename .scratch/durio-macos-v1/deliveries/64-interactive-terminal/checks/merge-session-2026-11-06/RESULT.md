# 64 枚举修复独立整合

本轮产品合并与必要检查通过；64、59 保持 open，整票接受和安全残余判定交 P1 协调者。

## 身份与合并

- 票候选：`ee36f8402c8d271dc683142a96a75648b869b833`；产品提交：`dea92606a714015561c2ea230957da99335e366a`。
- integration 输入：`5f48b50fc7c59b00c722a27407930c65f76bc388`。
- 合并提交：`826d3bad30d75f03d082922bf83568bfeb32a1c1`；父提交顺序与上述票候选／integration 一致。
- 检查前暂存树与提交树：`c72c23767c88ead608bbd7f01008360456007a5c`；256 个产品输入检查前后一致。见 [normal-hook-binding.json](normal-hook-binding.json)、[normal-source-before.json](normal-source-before.json)、[normal-source-after.json](normal-source-after.json)。
- 仅 64 issue 文本冲突，保留双方历史。45 个来源文件逐项符合票候选或 integration；无重叠产品改动，见 [source-provenance.json](source-provenance.json)。
- README／SYNC 保留 integration 字节；75=v33、72=v34，未新增迁移或协议。产品保留 59 `refused` None 守卫与 bounded stop、Gateway WNOWAIT／collect、72 persistent Pending／Review／Restore、63 after_write。
- 无 Co-Authored-By；未推送、未写 GitHub、未合主线。

## 当前验证

| 检查 | 结论 | 证据 |
| --- | --- | --- |
| 公开只读 session／PID 1 API | 2 PASS，RUST_TEST_THREADS=1；恢复时输入不变，复用 | [receipt](readonly-platform/receipt.json) |
| 当前真实宿主停止／session、72 Pending／Collected、59 bounded／阴性自检、63 after_write | 21 PASS，RUST_TEST_THREADS=4，输入前后相同 | [receipt](contracts-green-2/receipt.json) |
| 有限交互字节流、EOF、边界失败 | 2 PASS，RUST_TEST_THREADS=4，输入前后相同 | [receipt](supervisor-green/receipt.json) |
| 正常 merge commit hook 完整 pnpm check | PASS；desktop 769／0／18 ignored；Rust 合计 895／0／21 ignored | [完整原始输出](pre-commit-merge.txt)、[提交绑定](normal-hook-binding.json) |
| 593 份既有归档／31 份回执／标准比较 | 哈希 PASS；canonical 13 K、原 1 INVALID 保留 | [归档审计](archive-audit.json) |
| 49 旧位点及新增过滤 | 37 实际失败／9 存活／3 编译 INVALID；新增 2 个实际失败另计；69 次原始输出哈希一致 | [矩阵审计](matrix-audit.json) |

ignored 不算通过。既有 mutator／覆盖率／CRAP 证据按源码来源复用，没有重新运行旧全部变异。fullhook 主体结束后立即通知 root 释放窗口；后续只补记录、docs 检查和 FF-only。71／68／76 新候选及 50 未提交报告修复没有混入本轮。

## 独立核对与安全边界

fresh merger 独立于实现者，以一次本地双轴核对审阅同一固定候选：Standards 0 个新增阻塞，Spec 0 个新增阻塞；已知未决范围如下。详见 [independent-review.json](independent-review.json)。

`list_pids` 先取 libproc 实际写入前缀，再过滤非正 PID，再转 u32；PID 1 保留，原权限错误传播未改。8 个存活的解释限定在已记录路径／环境；PROC_ALL 参数、TIOCSCTTY 等本机对照不提升为全内核等价。缓冲初始化、截断尾部与当前 watch 消费的推导可从实现核对，但不扩大到任意消费者。

ESRCH false→true 保留为安全覆盖缺口，不称全 K 或全域等价。`signal_process` 只支持 TERM／KILL，不能伪称 signal 0 的只读验证。没有向已回收、可能复用或无归属 PID 发送 TERM；merger 没有手工组信号或 KILL 清理；正常 pnpm check 沿用已授权的既有受控测试机制。

[检查后只读进程审计](post-hook-process-audit.json) 在可返回的 PPID1 cwd／本树 executable 范围没有发现本树进程；lsof exit 1，934 个 PPID1 中返回 630 个 cwd，属于部分可读范围，不证明全机或所有 tempfile 孤儿均不存在。merger 未发任何清理信号，未处理其他进程。

## 首次失败与暂停历史

1. [首次来源审计](source-provenance-first-failure.json) 误要求原票最终九份源码全部等于当前候选；其中 terminal.rs 已有 integration 的 72 恢复与启动身份改动。随后按每文件来源核对通过；这是审计前提失败，不是产品或测试失败。
2. 首次宿主联测 [contracts-green](contracts-green/receipt.json) 进程 exit 0、实际 21 PASS，但 expectedTests 误列辅助函数 finite_fx，回执正确为 INCOMPLETE。保留原计划／回执／输出；修正清单在新目录重做得到有效 PASS，见 [更正记录](contracts-first-incomplete.json)。
3. root 曾因 71 单线程子报告解析问题暂停后续 fullhook；[READY](READY.json) 保留当时 MERGE_HEAD／暂存树及 22 个预期目标（含上述误列辅助函数），[恢复放行](resume-permission.json) 明确使用 RUST_TEST_THREADS=4。没有重跑此前适用的静态／只读检查。
4. 本轮正常 fullhook 一次通过，无产品修复或门禁绕过。既有信号、EOF、权限及预算 INVALID 与重做原始材料未改。

## 交回

64 open：待 59 writer-readiness 后续，以及协调者对 ESRCH 安全残余的接受／关闭判断。59、63 的前置状态不代改。72 A／B 未答，73 不启动。未运行 GUI、真实模型、真实 Keychain、签名或 TCC，未访问默认宿主数据，未清理 target／worktree。全局 README／SYNC 保留 integration 原文，汇总状态由协调者统一维护。
