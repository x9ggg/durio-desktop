# 59 测试就绪修复独立整合

候选 `e2e5cf5aeb8b712a6a912947b114fc954eb8cd71`，代码 `34cbbb985d87be4d0ba7aab0673e873bb6fdd50e`；集成输入 `90a9c3a384994b7d04105b87a50bd74dc6dbf015`。双方初始干净，独立 merger 先在票树合入集成分支，正常合并提交 `d264ffe62b679bd0b4aeb2e60985ff1aeeb38933`。没有冲突、新迁移或协议改动；集成侧只带入45份 `.scratch/` 归档。

## 独立核对

[31项静态与复用审计](initial-audit.json)全部通过；[原59归档blob清单](original59-archive-blobs.json)的1551件保持原字节。旧writer工作树只读，HEAD及stop暂存blob与来源manifest一致；47文件360152字节在原路径、副本、manifest之间全部相同。manifest SHA仍为 `e745d79c50d2f32866430ca70f10e886bcd4dddc447d145cd1f9798e69223022`，旧未提交记录没有清理。

writer命令的顺序确为`trap '' TERM`、首次日志、循环写入；父shell另写PID，因此PID本身不能证明trap已安装。新等待在非空日志之后才Stop，10s／25ms界限、真实shell exit 143／signal 15、forced=true、两个PID退出及200ms后不再写入的原断言均保留。supervisor只在read→trim→parse成功后继续；同仓pid_in采用相同语义。10ms轮询、5s握手期限、3s有限child、取消及真实身份／退出断言均未变，产品字节不变。

旧实际完整hook的唯一失败确为`ParseIntError { kind: Empty }`，修复前supervisor与该失败HEAD逐字节相同；输出SHA `737bdc71c2d94f36a3c7e8fbfbb59b1b6f93143a0d9264c151af63cd90b54085`。71首writer失败原件SHA `568faf2ffd233a47b4fb90c021de4de237c5a97abc2231dfe5689127fbbe654a`，只证明当时forced=false与预期不符，仍没有直接证明首失败的确切原因。首次ENOSPC及所有既有失败、存活、INVALID记录均保留。

本次聚焦独立评审：规范轴0项硬违反／0项可选smell；规格轴0项遗漏、越界或错误。没有另起修复循环。

## 检查复用与正常hook

297个[非归档跟踪文件](non-archive-blobs.json)在当前候选、实际合并暂存树和受检代码之间完全一致。153份定向声明输入的当前哈希等于回执的运行前后哈希，原始产物哈希也一致。全量检查的输入、依赖声明、配置和环境没有变化，因此复用代码提交的正常pre-commit，不因进入merger阶段重跑Rust或统计指标。

复用完整hook：desktop **769 passed／0 failed／18 ignored**，platform lib32／0、supervisor native30／0，其余workspace零失败；统一`RUST_TEST_THREADS=4 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS=2`。被检暂存树与代码提交树同为`768d870412f97f1d0524d266173b2aa0904dfa53`，原输出SHA `0705751ae98adb0098d5260b97ab34b0ceb6b3254594d7ab5d2cd2d6ba9bb701`。两个本轮用例都在该完整hook通过。

继承72项合同在上述完整hook原输出逐项命中ok；另核对恢复／终端／重启的85条结果，82通过、3 ignored（1个人工seed、2个由主测试以子进程运行的child入口），无失败。初次文档汇总误写84／1，原始行回读已识别并更正，未修改原输出。63 after_write与同毫秒七边界、64 PID／会话身份及未决占用、72持久Pending的Review／Restore拒绝与Collected再准入、59最终派发／发送两种顺序及Gateway WNOWAIT后收束均保留。迁移仍为75 v33、72 v34，共34条。

本次[正常合并hook原输出](pre-commit.txt)真实结果为 **SKIP**：45个暂存路径均为归档，无受维护内容可检查；没有绕过hook，也没有把SKIP说成新一轮pnpm check。原输出SHA `92bc292e0ce6e0b75bcd010321d193437de73f9e573f19992c8e7ce67c0f9540`；[hook结果](merge-hook-result.json)绑定两父提交与实际合并tree `d89d94f26f0e76f93e5587bbfc1c8ca6ba627a3f`，等于[受检暂存树](merge-input.json)。本次新归档和59票追加记录另经正常docs-only提交。

59票的`pnpm docs:format`与`pnpm docs:check`均PASS；[文档检查回执](docs-check/receipt.json)保留输入前后哈希与实际原始输出。本目录归档按仓库约定excluded，没有把它说成经过维护文档格式检查。

## 边界

59保持open，最终接受和关闭交协调者；63／64／68／71未在此关闭，72 A／B未答、73未启动，75串价修复仍在另一树。测试行被静态工具排除、coverage／CRAP为N/A的口径保持，没有将scan-only或零新增产品位点称为KILLED，未借此豁免产品指标。

既有有限sleep60自然到期后本树PPID1范围孤儿为0的原只读记录保留；本次没有运行新进程夹具或发送任何清理信号。setsid脱离进程组的既有范围限制、人工与真实凭证ignored范围保留。未清理target／worktree，未push／main／GitHub／GUI，未访问默认宿主数据、真实模型、Keychain、签名或TCC，无虚假署名。

行动记录见[LOG.md](LOG.md)。后续只允许本地FF-only到集成分支；真实最终HEAD与两树clean状态由交接时的Git回读报告。
