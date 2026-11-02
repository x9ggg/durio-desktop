# 票 44：本地交付材料

日期：2026-11-02。分支：`codex/p0-44-pi-reply-trace`（自 `7d64299e`，包含票 43 实现 `19266db1` 与 P0 规格 `fbe3a2c5`）。责任票：[44：发送一句话，收到 Pi 回复并查看 Trace](../../issues/44-pi-reply-and-trace.md)。实施、验收证据与剩余问题以责任票 Delivery record 为准；本目录只归档实机截图。均未推送。

## 截图（本机 `tauri dev`，假上游＋合成凭证）

| 文件 | 内容 | SHA-256 |
| --- | --- | --- |
| [44-01-run-completed.png](screenshots/44-01-run-completed.png) | 一句输入 → 已完成 → `SYNTHETIC_MODEL_REPLY`；Trace：pi-sdk 1.4.0／adapter 0.1.0、中继端点、usage 5/0/3/0/8 来自 `response.completed` | `7f3c70f7159e6356196ce8c496f1696fa7df76e2cdc4957c3427116109ce5101` |
| [44-02-trace-records.png](screenshots/44-02-trace-records.png) | 点开后从 Blob 读回的请求 payload（已脱敏）与按序、带相对时间的 6 个响应事件 | `3d7cb330e494c1333984de684424ef781370d5f617b51c8f7241f8e977239291` |
| [44-03-stream-cut-run.png](screenshots/44-03-stream-cut-run.png) | 评审修复后复验：`durio-fake:stream-cut` → 失败 · 模型调用，保留部分输出；Attempt 为响应流中断，usage 各项「未返回」 | `cffaf16f039f5ab7ef0caea7dab92416d479beed0e28568b473d5b5d532f61f2` |
| [44-04-stream-cut-records.png](screenshots/44-04-stream-cut-records.png) | 同一 Attempt 的请求原文与中断前收到的 4 个事件、传输错误；无补造的 completed | `9167f385084cc41f9d3e24e8ff1a05d0c7e403f1d1e07b8d4c7a2edc6890993b` |

01／02 摄于提交 `4b55374a`（组件重构前）；03／04 摄于 `f427e13a`（评审修复后）。截图不证明退出收束或无凭证泄露，相应证据见责任票。

## 评审修复后的实机截图（2026-11-02，提交 `6a585f95`）

本机 `tauri dev`，假上游＋合成凭证（服务名称里也放了凭证值，界面显示为 `[REDACTED]`）。最终候选 `78b8307e` 只改了媒体类型大小写、头名脱敏与判定合并，由自动测试覆盖，未重新截图。逐项说明见责任票 Review fixes。

| 文件 | 内容（选中的 Run／Attempt） | SHA-256 |
| --- | --- | --- |
| [44-05-review-stream-cut-partial-usage.png](screenshots/44-05-review-stream-cut-partial-usage.png) | Run `01a198e5-cef5-72c8-8dda-eda87e3d4b01`（`stream-cut`）Attempt 1：响应流中断 · HTTP 200；usage「最终用量未知 · 已知部分值来自累计快照 response.in_progress」，5（部分）/未返回/1（部分）/未返回/6（部分） | `fbba1137f7c9aff5876231dd4767a728bb8f365ad8a96c177d74ca1b83f6adf8` |
| [44-06-review-echo-stream-redacted-records.png](screenshots/44-06-review-echo-stream-redacted-records.png) | Run `01a198e6-b0b4-739d-bdcd-b58835c07d4a`（`echo-key-stream`）Attempt 1：完成，最终 usage 5/0/3/0/8；持久记录中事件 #2 名为 `synthetic.echo Bearer [REDACTED]` | `78c324a28ca8531faba3f0e23726feb1dda56a382d4925150ebbf67f310d7fd8` |
| [44-07-review-sse-empty-interrupted.png](screenshots/44-07-review-sse-empty-interrupted.png) | Run `01a198e7-af93-71d0-9f79-d449cb25c784`（`sse-empty`）：失败 · 模型调用；Attempt 1 响应流中断 · HTTP 200，「响应流在终止事件之前结束」 | `a7332ac2d316d191413abc4223d3280e129b1f15d9296cb8b11bd2d7ec5f8402` |

44-01～44-04 保留为原候选上的历史证据，不因本轮更正而改写。

## 第二轮复审修复（2026-11-02，候选 `9725ddf1`）

本轮（F1 拒绝原因脱敏、F2 完成判定）没有界面布局改动，也不影响上述截图中的结论，因此未新增截图；证据与理由见责任票 Review fixes round 2。

## 最终复审与本地收尾（2026-11-02）

接受候选为 `27e4a3271d5ef06230189bcea97c3fd9bb5b6f28`（产品代码最终提交 `9725ddf1`）。独立 Standards／Spec 均无当前发现，F1／F2 和编号勘误闭合；用户随后要求「进行收尾」，本地接受并关闭票 44。接受范围、历史偏差与限制见[责任票 Closeout record](../../issues/44-pi-reply-and-trace.md)。票 45 前置已满足但未启动，父票 42 与 P0 真实服务验收状态不变。

- [最终独立复审汇总](review-final.md)：两位 fresh-context reviewer、固定范围、闭合依据与检查适用限制。
- [原始候选清单](reviewed-candidate.json)：103 个冻结文件的身份与哈希；源码可从所列候选提交恢复。
- [原始检查输出](checks/)：F1／F2 的 RED、两次 `pnpm check` 及 crapper／dryer／mutator 输出，均按原字节归档；最终检查为 137 项通过，收尾未重跑。
- [归档回执](artifact-receipt.json)：文件 SHA-256、字节数、来源与候选身份；不包含回执自身。

`mutator.txt` 的原始“杀死”报告仍保留；其中 `&& → ||` 最初是误报，之后在 `9725ddf1` 补了可区分用例才实际杀死。历史 TDD 偏差、后补测试与旧截图均不改写。收尾只追加记录，不修改产品代码或测试，不新增实机观察；所有提交仅本地保存，未推送、合并、发布或写入 GitHub。

两份 `checks/pnpm-check*.txt` 的原始末尾空行保留，完整暂存 `git diff --check` 会报告这两处 `new blank line at EOF`；排除这两份原始输出后的文档／元数据检查通过。未为清除空白提示而改写原始检查输出。
