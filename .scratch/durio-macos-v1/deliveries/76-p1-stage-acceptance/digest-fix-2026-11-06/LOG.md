# 76 证据摘要脚本独立修复日志

- 2026-11-06：在 `codex/p1-fix-76-digest`、基线 `5f48b50fc7c59b00c722a27407930c65f76bc388` 确认干净工作树；读取 AGENTS、testing、issue-tracker、domain、76 票及方案。此任务只做合成准备，不认领或启动 76。
- 读取 `implement-spec`、`ub-mode`、`tdd`，以真实 `/bin/bash plan/evidence-digest.sh <input> <output>` 为行为入口。保存基线脚本到 `original/evidence-digest.sh`。
- `checks/01-path-red` 实际失败先命中夹具对 `/var` 与 `/private/var` 的过强路径断言，不能证明漏项。保留原始 receipt/stdout/stderr 和 `original/01-root-alias-test.mjs.txt`，将临时目录规范化后继续；没有改写第一次输出。
- `checks/02-path-red` 是目标缺陷的首个有效 RED：`EXTERNAL_SAME_BASENAME_MUST_BE_HASHED`，实际清单只有 `run.txt`，漏掉 `receipt.sha256`。修复为物理目录下的完整路径精确比较，不再按 basename 排除；`checks/03-path-green` 同一入口通过。逐文件调用 shasum 同时避免空列表被 xargs 当成 stdin。
- 正常 hook 需要 pinned Node，原树按准备范围未复制 sidecar。协调者明确允许仅复制既有 integration 的 `apps/desktop/sidecars/node/bin/node`；来源 `/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`，源与副本均为 `v26.13.0`、SHA-256 `533bd644c5ae0e0ea3a80e433aad16b817447ccba1e1eea701875eac80cb75d4`。未 fetch，未复制其他 sidecar 或 Cargo target，副本被 Git 忽略。
- 首个本地提交 `93ec9d81b89402a73089b386ca2131cdc418334f` 固定路径排除修复及首轮证据；正常外层 hook 回读为 `SKIP / no maintained content to check`，没有进入产品检查。原始 TAP stdout 自带空白行，`git diff --check` 的空白提示只排除这些原始 stdout/stderr，不改写其字节。
- `checks/04-staging-red` 证明固定 `.partial` 路径会覆盖并移走原有同名证据；改用输出父目录内的 `mktemp` 独占文件及 EXIT 清理，`checks/05-staging-green` 通过。
- 补充树内嵌套输出、路径中的空格／Unicode／glob 字符、相对路径与目录符号链接、空树、现有输出和中途哈希失败。`checks/06-pipeline-red` 实际证明 find 与 sort 已返回错误仍发布清单；启用 pipefail 后 `checks/07-pipeline-green` 通过。哈希中途失败保留诊断并清理半成品。
- `checks/08-publication-red` 证明悬空输出链接会被覆盖、哈希期间出现的新输出也会被覆盖；补充 `-L` 保护和不覆盖发布后，`checks/09-full-green` 的 11 项通过。该中间轮使用硬链接发布；最终改为 `mv -n` 并显式核对临时文件已移走，保持原脚本可写输出文件系统的适用范围，不增加硬链接要求。
- 最后增加树内空目录与无效输入／输出父目录检查；`checks/13-final-green` 的 12 个指定真实入口测试全部通过，无 skip／TODO。最终脚本仍用两个显式参数、相对路径顺序、原 SHA-256 行格式及 root／generated_at 头，只排除实际输出路径和本次临时文件。
- `checks/10-crapper`、`11-dryer`、`12-mutator` 是仅针对 Bash 实现的工具能力核对，原始输出分别为 `No source files to analyze.`、`No source files to analyze.`、`No source files to mutate.`。这些工具不支持 Bash，命令 receipt 的 PASS 只表示命令正常结束；本次没有 CRAP／重复度分数或自动变异结论，也不把 RED 当成自动变异验证。
- 最终 `/bin/bash -n plan/evidence-digest.sh`、`node --check evidence-digest.test.mjs` 与对夹具显式执行的 `pnpm exec prettier --check --ignore-path /dev/null .../evidence-digest.test.mjs` 均通过。只对维护中的 76 票运行 docs:check；交付归档按仓库规则排除，不声称普通 prettier 的 exit 0 证明了被忽略文档。

## 复现与证据

从仓库根目录运行以下命令，只创建并删除合成临时目录：

```sh
node --test --test-reporter=tap .scratch/durio-macos-v1/deliveries/76-p1-stage-acceptance/digest-fix-2026-11-06/evidence-digest.test.mjs
```

要重新保存 receipt，复用 `plans/13-final-green.json` 与 `pnpm check:evidence run`，输出参数须换成尚不存在的目录。`checks/` 中每轮均保存计划、原 stdout/stderr、输入前后哈希及 Git 身份；旧轮次保持原字节。最终行为输入是方案脚本和本夹具两个文件，实际哈希对象仅为夹具创建的普通文件。

本次没有运行 76 计划的 R1–R9 或 S1–S14，没有模型、Keychain、签名、TCC、默认开发数据、GUI 或远端动作，没有产品构建／全量 pnpm check。76 保持 `State: open`、`Assignee: none`、`Blocked by: 74, 75`；Tier A 候选、当次真实动作授权、预算与用户接受／关闭条件仍按原票和原方案处理。本任务只修复验收辅助脚本，不改变 18 行验收门槛；未改 README／SYNC／map、其他票或产品代码，未推送或合入主线。
