# R5 断网两项修复（2026-11-09）

分支 `codex/p1-fix-r5-offline`，起点 INT `28b1747519e67fbbd206e3a880427944d33c36ae`。证据：[checks/r5-offline-20261109](../../../checks/r5-offline-20261109/)。所有 Rust 运行都用本树 `./target`（`/Users/nineofour/.codex/worktrees/durio-p1-fix-r5-offline/Durio-desktop/target`，从 INT 的 `./target` APFS 克隆），`CARGO_INCREMENTAL=0`，未设 `CARGO_TARGET_DIR`，没有用共享 mutator-target。

## 缺陷 1：重试间隔（未改，待协调者决定）

规格把次数和间隔写死了。票 15「默认值（2026-11-01 收口后：实现默认值，不是验收项；来源票 23 首版）」原文：

> 暂态故障重试 ≤ 2 次（共 3 次），退避 1 s、4 s ±25%，`Retry-After` ≤ 60 s；连接 10 s、首字节 60 s、流空闲 120 s、单 Attempt ≤ 15 分钟、逻辑调用总 deadline 20 分钟

`relay.rs` 的 `RetryPolicy::DEFAULT` 是 `max_retries: 2`，退避 `[1 s, 4 s]`，乘 [0.75, 1.25] 的系数。R5 实测间隔约 0.9 s 和 4.5 s，都落在 ±25% 范围内，所以和规格一致。按任务要求，这一项不改。

选项：
- A（推荐）：保持不变，R5 的现象记为规格内行为。只连不上时才重试，3 次加起来约 5 s，短暂断网恢复不了，这一点由缺陷 2 的提示告诉用户「检查网络后重新发送」来补。
- B：用户在票 15／23 修订默认值，例如退避 2 s、8 s 或 4 s、16 s，次数仍为 2，仍在 20 分钟总时限内；修订后只改 `RetryPolicy::DEFAULT`，已有的时钟接缝和次数／时限用例不用改。
- C：只在「连不上」这一类故障上加长等待，例如等到网络可达。这会引入新的产品语义，不建议放在 P1 做。

## 缺陷 2：卡片显示中继原文 JSON（已修）

根因：Run 卡片的说明直接用 `status_detail`。这段文字是 Pi 转述中继自造 502 正文得到的字符串。连不上上游这个结构化事实只记在 Attempt 上，RunSummary 里没有，界面无从判断。

修复：
- `RunSummary.last_attempt_unreachable`：在摘要查询里由「本 Run 最后一个 ModelRequest 的最后一次 Attempt 状态是否为 `upstreamUnreachable`」推出。不需要迁移；只改 app 协议，控制通道 `PROTOCOL_VERSION` 仍为 11。
- `describeRun` 是唯一的映射点：模型阶段失败且这一项为真时，说明换成「无法连接模型服务：网络不可用，或服务地址无法访问。请检查网络后重新发送；连接错误原文见 Trace 中各次 Attempt 的记录」。其他失败照旧显示宿主记录的说明。
- 原文保留：核心库的 `status_detail` 不变，Trace 里各 Attempt 的传输错误也不变。

## 原生复核（签名 A 重建后）

断网后发送一次：
- 仍是 1 个 ModelRequest、3 个 Attempt，都是 `upstreamUnreachable`；间隔约 0.75–1.25 s 和 3–5 s，总长不超过约 6.3 s；Run 以 failed／model 结束。
- 卡片标题是「失败 · 模型调用」，说明逐字为上面那句，不出现 `durio-relay API error` 或 JSON。
- 打开该 Run 的 Trace，3 个 Attempt 显示「无法连接上游」，错误原文（dns error 等）照常可见。
- 联网后发生 HTTP 错误的 Run，卡片仍显示原说明。

## 检查结果

- 提交 `d0b3a3fe` 的产品 hook（`pnpm check`，经 heavy.lock）：exit 0，`status PASS`。Rust 1123 通过／0 失败／26 ignored；Desktop 前端 424、Gateway 48、脚本夹具 142 全部通过。日志：`checks/r5-offline-20261109/hook-commit1.log`。
- RED → GREEN：`ts-red-2`（`ts-red-1` 跑的是改名前的同一断言，保留）→ `ts-green-1`；`rust-red-1` → `rust-green-1`。
- crapper：`describeRun` CC 8／100%／CRAP 8；`summary_row` 9／100%／9；`closing_columns` 3／100%／3（定向 llvm-cov：`llvm-cov.lcov.info.gz`）。
- dryer：无候选。
- mutator：TS 4 个位点中 3 个被杀；`runRow` 的 `?? → ||` 存活，属于等价变异（`pauseLine` 只返回对象或 null，而且这个运算符不是本次改的）。Rust 改动的函数里没有 mutator 能变异的位点，SQL 子查询做了 5 个手工变异，全部被杀（`m/`）。m5 第一次 compare 时诊断文本写错，判为 INVALID，记录保留，改正后重新 compare 为 KILLED。
