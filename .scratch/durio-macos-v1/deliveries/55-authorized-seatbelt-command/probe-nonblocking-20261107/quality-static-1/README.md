# group1：真实静态质量检查已完成

结果见 [RESULT.json](RESULT.json)。没有执行 Rust、fixture、coverage、full、native 或 commit；73 仍拥有唯一 Rust 窗口。

- 真实 `dryer --threshold 0.8` 在指定两份本次源码和两份既有资源 helper 对照中报告 `No duplicate candidates found.`，输出指标为 `{:candidates []}`。[receipt](dryer/receipt.json)、[原输出](dryer/stdout.txt)、[计划](dryer.plan.json)、[指标快照](dry.edn)。
- 真实 `mutator --scan --no-coverage --lines 205,...,242` 报告 `Scan: 0 mutation sites in apps/desktop/src-tauri/src/supervisor.rs`。[receipt](mutator-scan/receipt.json)、[原输出](mutator-scan/stdout.txt)、[计划](mutator-scan.plan.json)。实际执行 mutants 为 0，K 为 0；旧 bool 保持 retired 和历史未测事实，不制造替代位点或测试命令。
- 两项均为项目 evidence 的 `command/check` receipt，进程 exit 0、signal null、timedOut false，输入前后相同；它们不声称执行了业务测试。第一次输出与所有原始文件保留，无 INVALID。
- 当前 AFTER 的 163 项源码＋4 份生成配置仍稳定，已存 BEFORE／AFTER binary 和工具源码 SHA 通过静态核对。当前 own HEAD 为 `50ce3a7a`；INT `3fc708e9` 的产品／脚本／规则差异为空，仅有档案变化，所以既有产品证据适用性可复用，未机械合并或重跑。

coverage 仅做只读盘点：[cache inventory](coverage-cache-inventory.json)、[budget／ready 条件](coverage-cache-budget.json)。建议复用现有 `/Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`；其中 COV host `debug/deps/durio_desktop-5cfeeb9c232f68c8` 和 17 份配套文件实测 237.71 MiB。旁边的 `target/coverage` 只是报告目录，不是独立构建缓存；不复用旧 binary／profiles／LCOV 来证明新 probe。

本次 host-only coverage 预计新增约 0.5–1.0 GiB，建议保留 2 GiB 余量。模型使用两代现有 host 工件、两份最大 host binary 和 128 MiB 新 profiles／LCOV allowance，约 0.724 GiB；这是大小估计，非硬性上界。没有复制整个 target，也未写入共享 target。只读时空闲 6.65 GiB；73 完成、root 授予 coverage 窗口后仍须重新核对 fresh ≥4 GiB、目标占用、实际配置和被保护产物。

当前 PLAN 已更新为 group1 完成、coverage／crapper 待窗口：[PLAN.json](../quality-prep/PLAN.json)。没有当前 mutation site，因此不需要准备 mutant worker。
