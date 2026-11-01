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
