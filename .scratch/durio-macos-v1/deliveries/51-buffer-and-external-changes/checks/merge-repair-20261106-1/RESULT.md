# 票 51 重开修复：本地集成核对

2026-11-06，Codex merger 从干净票树 `f40068849f03f1daabdf288306c9bbec6aaa93f9`，在票分支先合入固定集成 tip `230c03b34f00f7b651d653a95881c5fe0f785ff5`。合并提交为 `fd60f00070522d875ade347db012abb23340d146`，树为 `b6283b03fe90da4074d3a530186b5667fa135998`；无冲突，无迁移或协议改动，没有添加 coauthor trailer。票保持 open，由协调者处理接受与关闭。

## 证据与接缝

- [evidence-audit.json](evidence-audit.json)：使用仓库 `compareMutation` 重新核对七份最终比较，全部 KILLED；同样校验 receipt、计划及 stdout／stderr 原始哈希。旧 `drop_draft` 两份比较仍为 SURVIVED，保留原结论；不将删除冗余代码称作杀死变异。合并前 145 个源输入与最终通过基线逐份哈希一致。
- [source-audit.json](source-audit.json)：票 51 五个改动源码与固定票 tip 相同；票 58 的 `pause.rs` 测试钩子、`tests/pause.rs` 与独立证据保持集成版。145 个输入仅这两个预期文件相对票 51 基线变化。没有冲突或共同修改源码，直接使用正常 hook 对合并输入执行一次完整检查，不额外重复同范围定向运行。
- [hook-summary.json](hook-summary.json)：`CoreStore::drop_draft` 返回 `Result<()>`，原来两个布尔变异的比较表达式及 Buffers 的丢弃映射已删除，公开 Tauri 返回类型仍为 `Result<(), String>`。删除失败、错误传播和幂等行为由交付用例保留，合并后完整测试通过；hook 后 145 个输入仍符合预期哈希。

## 检查与收尾

正常 `git commit` 的 pre-commit 完整 `pnpm check` 一次 PASS，见原始 [pre-commit.txt](pre-commit.txt)：协议、格式、受维护文档、类型和 Clippy 通过；前端 320、Gateway 48、工具夹具 106；宿主 698 passed／0 failed／15 默认 ignored，其余 Rust workspace 检查全部通过。本次无 hook 失败；票 51 原交付的首次 Gateway 收束失败与聚焦复跑、第二次完整 PASS 原样保留。

完整暂存差异的 `git diff --check` exit 2 来自集成侧原始 stdout／mutant diff 的空白；[原始输出](diff-check-raw-evidence.txt)及[退出码](diff-check-exits.json)保留。产品、工具及维护文档范围的差异检查 exit 0；未为消除空白修改原始材料。

hook 完成后发现本票树 `crates/platform` 下一个 `sleep 60` 孤儿 PID 85576，见[首次审计](orphans-after-hook.json)。再次逐项核对 PID、PPID、UID、启动时间、cwd 和 command 完全相同后，只向该 PID 发送 SIGTERM，见[处置记录](orphan-individual-term.json)；未发组信号或清理其他进程。[末次审计](orphans-final.json)为 0。

本轮仅本地检查、提交及子分支／集成分支合并；未启动原生 app，未访问默认开发数据区、真实模型／凭证、Keychain、签名或 TCC，未推送、写 GitHub 或合并主线。票 51 的原生验收适用限制保持交付版，当前证据不扩大为新的原生接受。
