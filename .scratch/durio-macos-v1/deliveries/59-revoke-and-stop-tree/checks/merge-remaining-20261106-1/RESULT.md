# 59 剩余项独立整合核对

票候选 `77ee1c939981503e3dd5d5f1503a5ea6034825fe`（产品 `cd2aa4493e594f78d90a2025cb2042a8fcd111cb`），集成输入 `2c413e4304068066192eb3e117cd327b1c0e883a`。双方初始干净；把 integration 合入票树，合并提交 `cefdc7b4b69d026311b214eaac8a34a1fe5edf63`。仅 59 票据 Assignee／追加记录发生文本冲突，保留两边记录；没有生产冲突、迁移或协议变更，未加虚假 coauthor。

## 行为与证据

唯一生产改动 `supervisor::refused` 要求 `Some(exit)`：None 不再被 `!= Some(Code0)` 误判为阴性自检通过；Code0 与 canary 仍拒绝，非零 Code 与明确 Signal 保持既有契约。核对了首 RED、GREEN、回退 guard 的有效 K，当前函数和两份测试文件与票候选逐字节相同。真实 Seatbelt 阳性／阴性自检及启动拒绝入口在本次候选通过。

原归属多重集合精确为 **64 = 历史已测 39 + 本轮 25**。本轮为 **22 K／2 编译 INVALID／1 等价 S**；S 的 `rule_version` 占位只被忽略版本的规则身份键消费。58 两个遗漏 RM 点均有效 K。历史四存活与 relay timeout 的有效后续比较保留，Gateway 两个 bool pattern 保持编译 INVALID。10＋9 份历史手工比较与本轮结果互相补充，没有把原工具标签重新称为全部 canonical K。

[独立复用审计](reuse-audit.json)核对 47 份最终比较及其 baseline／mutant 回执和原始产物哈希、56 份本轮运行索引回执；原 59 全目录 **1440 件字节不变**。首版审计错误地要求编译 INVALID／等价 S 也出现失败诊断，其 false 原件保留在 [attempt1](reuse-audit-attempt1.json)；更正分类核对后 PASS，未修改产品或原报告。

两处安全网时间变异的实际失败归属已核对。第一处同一失败段含 Duration 下溢及主测试“必须关闭监督器”的断言失败；原 canonical K 保留，要求第二个 panic 的额外 compare 仍为 INVALID，没有计作 K。第二处提前关闭通道，使有效宽限内的迟到协议结果不可观察。有限协议夹具的 exit 5 是协议证据，实际 OS exit／Seatbelt／后代收束由既有真实入口与本次检查补足，未混称。

## 新检查与绑定

- [定向检查](contracts-green/receipt.json) PASS：72／0／0 ignored。覆盖真实 Seatbelt 自检、停止在握手／最终派发／模型发送的两种顺序、实际 OS exit 5、记录缺口、暂停／撤销，以及有限停止探针、63 七边界、72 Pending 拒绝与 Collected 再准入。
- 正常 `git commit` hook 的 [pnpm check 原始输出](pre-commit.txt) PASS：desktop **764／0／18 ignored**、platform lib **32／0**、supervisor native **28／0**，其余 workspace 零失败。协议、格式、文档、类型、Clippy、Node 与全部 Rust 检查均执行；人工／真实 Keychain ignored 仍未验证。
- [提交输入](pre-commit-input.json)与[结果](hook-result.json)绑定实际 commit tree `723120ff112b94229374dac04d0e1a577d3ea350`，等于受检暂存树；源文件和定向检查声明输入的哈希未变。
- 新生产函数与原指标输入逐字节一致，复用 `refused` 覆盖 100%、CC 4／CRAP 4.0、dryer 0.8 无候选；未重跑仍适用的历史变异或指标。其他函数不借此宣称达标。
- 63 `after_write` 接缝与七边界、72 持久 Pending 的 Review／Restore gate、Gateway WNOWAIT 观察后收束均保留；迁移仍为 75 v33／72 v34，共 34 条。

正常 hook 与 commit 完成后，既有 `crates/platform/tests/session.rs:22` 的有限 `sleep 60` 尚持有输出管道。[初次只读盘点](orphans-after-hook-initial.json)保留 PID／PPID／cwd／启动时刻／可执行文件；该 child 自然到期，管道正常 exit 0，[最终本树 scoped 孤儿为空](orphans-after-hook.json)。没有发送清理信号。

## 保持的边界

票 59 **保持 open**，接受与关闭由协调者处理；63 的完整关闭仍等 59。72 A／B 未答，保持 open，73 未启动。本轮未访问默认宿主数据区、真实模型、Keychain、签名、TCC 或 GUI；没有 push／main／GitHub 操作，未清理 target／worktree。既有进程组外 setsid 范围限制未扩大，未宣称整个 P1 通过。

协调者另交接：71 候选正常 hook 曾在既有 writer 的 forced 断言失败，另一轮在 terminal 临时端口占用失败；focused／后轮通过不能追认历史原因。本树 writer 本轮通过，没有为这些交接改源码或重跑。后续全量窗口由协调者串行安排。

[行动日志](LOG.md)保留本次步骤与原因；各轮首失败、存活、INVALID、指标命令失败、安全坐标停机和原始输出均保留。
