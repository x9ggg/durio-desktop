# 票 56 交付材料：重复提交与重连不重复执行

责任票：[56-durable-command-replay](../../issues/56-durable-command-replay.md)。本目录只放本票的证据原件；结论与逐项验收见责任票的 Delivery record。

## 目录

| 路径 | 内容 |
| --- | --- |
| `plans/` | `pnpm check:evidence run` 的计划（RED／GREEN） |
| `checks/red-store` → `green-store` | 核心库：回执、事件、缺口、流式输出的读写为桩时 4 项失败 → 实现后通过 |
| `checks/red-host` | 宿主忽略幂等键与序号时 9 项失败；其中 4 项脚本化假 Gateway 用例因夹具把换行写进 JS 字符串、假 Gateway 没能握手而失败，**无效** |
| `checks/red-host-scripted` | 修正夹具后重取：9 项均按预期断言失败（有效 RED，含上面 4 项） |
| `checks/green-host`、`green-host-2` | 实现后通过；`-2` 是 CRAP 拆分、测试修正与补充用例之后的全部 11 项 |
| `checks/red-gateway-ts` | Gateway：桩下滞后用例让被交出的命令一直等宿主回复，整个运行超时（**无效**） |
| `checks/red-gateway-ts-2` → `green-gateway-ts`、`green-gateway-ts-2` | 加上「仍在等宿主」的期限后重取：6 项失败 → 通过；`-2` 含补杀变异的两例 |
| `checks/red-ui-ts` → `green-ui-ts` | 前端纯函数：3 项失败 → 通过 |
| `checks/pre-commit-*.txt` | 提交 pre-commit（`pnpm check`）原始输出；`-invalid-no-cargo` 是 shell 未载入 cargo 环境、检查没有跑起来的那次 |
| `native-2/` | 补证（2026-11-03）：原生 WebView 中真实 `invoke` 提交、同键重放与冲突、WebView 重载与重启后的恢复、核心库回读；说明与哈希见其 README |
| `checks/crapper-*.txt`、`dryer-*.txt`、`mutator-*.txt` | 质量工具原始输出（隔离副本上运行，见各文件首行）；`*-invalid-*` 为无效运行，原因见责任票 |
