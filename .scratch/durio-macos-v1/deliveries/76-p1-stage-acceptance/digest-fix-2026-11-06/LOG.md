# 76 证据摘要脚本独立修复日志

- 2026-11-06：在 `codex/p1-fix-76-digest`、基线 `5f48b50fc7c59b00c722a27407930c65f76bc388` 确认干净工作树；读取 AGENTS、testing、issue-tracker、domain、76 票及方案。此任务只做合成准备，不认领或启动 76。
- 读取 `implement-spec`、`ub-mode`、`tdd`，以真实 `/bin/bash plan/evidence-digest.sh <input> <output>` 为行为入口。保存基线脚本到 `original/evidence-digest.sh`。
- `checks/01-path-red` 实际失败先命中夹具对 `/var` 与 `/private/var` 的过强路径断言，不能证明漏项。保留原始 receipt/stdout/stderr 和 `original/01-root-alias-test.mjs.txt`，将临时目录规范化后继续；没有改写第一次输出。
- `checks/02-path-red` 是目标缺陷的首个有效 RED：`EXTERNAL_SAME_BASENAME_MUST_BE_HASHED`，实际清单只有 `run.txt`，漏掉 `receipt.sha256`。修复为物理目录下的完整路径精确比较，不再按 basename 排除；`checks/03-path-green` 同一入口通过。逐文件调用 shasum 同时避免空列表被 xargs 当成 stdin。
- 正常 hook 需要 pinned Node，原树按准备范围未复制 sidecar。协调者明确允许仅复制既有 integration 的 `apps/desktop/sidecars/node/bin/node`；来源 `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，源与副本均为 `v26.13.0`、SHA-256 `533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4`。未 fetch，未复制其他 sidecar 或 Cargo target，副本被 Git 忽略。
