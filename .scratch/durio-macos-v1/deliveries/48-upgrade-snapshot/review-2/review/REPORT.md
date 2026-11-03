# 票 48 review-2 汇总

固定范围：4baa82412797321b0add237dc810fd04f10f364b → b277a814ada68a4d2e5febeb3f44b8165c5bb223。
最终代码：3de03a83a8a2dfaf042ef8a1b8a0533476be7e12。分支 codex/p1-48-upgrade-snapshot。
独立 Standards、Spec reviewer 分别以新上下文复审；汇总者另核对证据并独立重现负版本路径。

## 结论

R1 与 R3 未发现具体残留。R2 原只读旧库的可写打开失败已修好，但相邻分支仍丢已完成核对，未完全闭合。
Standards 1 项 P2，Spec 1 项 P2，合并为一个可证问题，不重复计数。无额外可选 smell 或扩围发现。

## R2-remaining / P2：inspect 的空值和错误出口丢掉已完成进度

约束：票 48 第 27 行要求“可见诊断说明实际完成到哪一步”；第 28 行要求完整性核对可回读；本轮修复明确要求核对相邻同根因分支。Standards 另对应 ub-mode Fix Root Causes。

触发 A（独立 Spec）：异常退出 + 已有空 SQLite 库（user_version=0，无对象）+ 核心库只读。startup.rs:130 将包含 Passed 的检查结果折叠成 None，:32-34 重置为 NotRun；本轮新增 WriteOpenFailed 在 :57-62 携带错误值。真实 viewStartup 同屏显示“上次未正常退出”和“上次正常退出，未执行”。
证据：/tmp/durio48-spec2-qxha3yy5/empty-readonly.json 与 empty-readonly-view.json。

触发 B（独立 Standards、独立 Spec、汇总者各自复现）：quick_check 通过后，将负 user_version 读作 u32，startup.rs:124-126 的转换失败进入 Unreadable，UI 报“未能核对”。Standards 使用候选原始 MIGRATIONS/P0_ROWS 生成 v7 库，仅翻转文件头版本字段一位；version=-2147483641，quick_check=ok，/ws 与 reply 保留。无需瞬时 I/O 故障，因此票 48:104 的“无法诚实触发”说明应修正。这是损坏头部输入，不声称健康库正常迁移会生成负版本。
证据：/tmp/durio48-standards2-_s8ys_wn/p0-readback.json 与 p0-view.json；汇总者 version-read-probe/result.json 与 view.json。

影响：两种场景均仍阻止启动、原库字节不变；缺陷是诊断事实失真，未观察到数据丢失或越过执行门控。应让检查阶段的空库结果和版本读取/校验失败继续携带实际完成进度，回归覆盖两种触发。无需调换完整性与版本核对顺序，也不需要扩大恢复产品。

## 证据核对与边界

- 260 项 PASS 适用于代码 3de03a83：Rust 165、前端 35、Gateway 24、脚本 36；76 个 inputs/inputsAfter 与当前文件哈希一致，plan/stdout/stderr 哈希一致；未重复完整套件。
- 25 份已复制首轮评审/探针文件匹配 SOURCE-SHA256；未复制的二进制、合成库等条目仍列于 archive-audit.json，不将缺失副本说成已归档。
- 三张旧截图及三份 host.log 与 baseline 字节一致；直接查看 48-01 后确认修正图注匹配画面。它们仍属于旧代码 900f8f2b 的原生观察。
- R1 四种中断路径的历史 RED/GREEN 及排他锁回归证据仍适用；旧 durio.lock 标记仅来自未发布中间版，P0 原实现不写 PID，本轮不额外列兼容缺陷。
- 未重新运行原生桌面；改名/目录同步单点注入、OS 崩溃及断电仍未验证。原历史证据缺口保留。
- 父票 47 SHA-256：30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564。
- 最终 HEAD 与固定候选一致，工作区干净；本轮只评审，没有源码/票据修改、提交、推送、GitHub 写入或关票。

独立报告副本：standards-REPORT.md、spec-REPORT.md；候选：candidate.json/source.diff；审计：evidence-audit.json/archive-audit.json。
