# K2 复核（最终 A/B，Apple Development 4WSZ5T33CY）

**PASS。** service `app.durio.desktop.dev.model-service`、account `durio-acceptance-k2c`（合成值），隔离 HOME `/private/tmp/dk2c-191710`（已删）。

| 步 | 结果 | 证据 |
| --- | --- | --- |
| 前置 | 精确查询 exit 44，stderr 为规定文本 | `precheck.*` |
| A（CDHash 5dfe72ac…，pid 79017） | 设置页保存合成凭证（地址 `http://127.0.0.1:47069/v1`、`fake-model`）→ 修订 1「可用」，无提示；条目 cdat `20261109111850Z`；登记 node/npm 后发 `Check durio-fake:echo-key-stream` → `echo Bearer [REDACTED]`，假上游 11:19:59Z authOk true；⌘Q 正常退出 | `created.*`、`shots-a-0*.png`、`fake-upstream-requests-after-A.txt` |
| B（CDHash 5656207c…，pid 81073，同一 HOME） | 启动即「可用」，发送同一句话闭环成功，假上游 11:21:06Z authOk true；**全程无钥匙串提示**（SecurityAgent 每 0.5 s 监视 0 命中）；正常退出 | `shots-b-01-echo-no-prompt.png`、`fake-upstream-requests-after-B.txt`、`../securityagent-watch.txt` |
| 清理 | delete exit 0；回验 exit 44 | `delete.*`、`postcheck.*` |

脱敏：合成值在本目录与临时 HOME 命中 0（`redaction.txt`），值文件已 `rm -P`。假上游为本会话后台任务，已停止。地址框首字符被吞一次（`ttp://`），已重填后保存。
