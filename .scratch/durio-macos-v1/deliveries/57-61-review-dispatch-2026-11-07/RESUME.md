# 57／61 真正 RED 前的接续入口

这是冻结的接续记录；已完成的检查与产品候选见 [RESULT](RESULT.md)。

工作树：`/Users/nineofour/.codex/worktrees/durio-p1-review-fix57-dispatch/Durio-desktop`；分支 `codex/p1-review-fix57-dispatch`；当前基线 `ccf3f654d9e9550afb3add8f421b937724541e2b`，tree `eba7333e2e5cfadd6264540e406ce4b2f12a56b4`。从最初 `b1943e47` 只快进 51／73 的档案整合。`git diff` 仅三条测试路径，生产实现仍是 INT 原字节。票据仍 open，未提交。

[当前 WIP 指纹](raw/wip-source.json)覆盖三条测试路径、原字节补丁、五项目标计划及检查脚本。最先读 [LOG](LOG.md) 和 [独立 Spec 第 2 项](../p1-coordinator/review-7dfd-20261107/spec.md)。已通过 `rustfmt --check`、`node --check`、Python／Shell／JSON 语法与 `git diff --check`；没有实际 Rust 结果，不能据此认定 RED 或修复。

1. 等 root 授予唯一 Rust 窗口，并确认当前 INT pin。若有新 INT：先查实际产品差异，保存现有补丁和源字节；只在自有树快进并三方重放相交测试，不操作共享 stash。RED 回执实际 HEAD 与源码指纹如实记录。
2. 在独占窗内用 `scripts/clone-inputs.py`（此目录下）从 `/Users/nineofour/.codex/worktrees/durio-p1-review-fix67-verification/Durio-desktop` APFS `clonefile` 私有固定依赖。运行私有 Node 的 `scripts/fetch-sidecars.mjs --verify-only`，回读 Node 与 Pi 版本；不运行 Codex。没有 fallback 拷贝，也不写旧源。
3. 从仓库根运行 `…/scripts/run-evidence.sh red`；脚本每次在 fresh 可用 ≥4 GiB 时才运行原 `pnpm check:evidence`。若首轮不是业务 RED，保留该 receipt，以不同目录名重试。五条业务负向：直接临时批准、未重声明的继承授权、首次文件写入且不可误封存、Workspace 根替换、同路径换 Node 后重新登记。只有实际替换目录或程序的可观察副作用才证明缺陷。
4. `rustc-audit.py` 记录本工作树实际编译的 desktop／Supervisor／平台源码与链接 `--extern durio_platform` 的路径和 SHA。用 `read-bindings.py ROOT RAW_STDERR RECEIPT_JSON SHARED_TARGET/debug/durio-supervisor RUSTC_AUDIT_LOG…` 匹配 Cargo 真正执行的桌面测试二进制及其实际监督器；编译平台产物必须与对应源文件 SHA 匹配。取证后释放 RED 窗口，保留实际原始回执、profile 和二进制身份。回收仅在明确授权且确需时用 `release-linked-objects.py` 的本轮精确候选，无通配删除。
5. 业务 RED 后改生产：最终派发锁内校验登记 Workspace 根（复用 `RegisteredRoot::open`）、本次捕获的真实工具链候选和 `ExecutionBasis`、声明和 profile 携带的临时批准对象，之后才落库并交出。标准 shell 的交出意图也移入该锁。保持文件最后脏缓冲探测、M38 首次封存的原子提交、Verification 同次真实工具链事实、控制优先和 Start 同步登记／入队。CLT、系统和 Workspace 规则保持已定路径语义。
6. 获后续独占窗后做 GREEN、实际 LLVM／CRAP、dryer、窄位点变异与普通提交 hook，保留失败原件及适用性。没有跳 hook、没有推送或改 INT；最终交 fresh merger 与独立复审。
