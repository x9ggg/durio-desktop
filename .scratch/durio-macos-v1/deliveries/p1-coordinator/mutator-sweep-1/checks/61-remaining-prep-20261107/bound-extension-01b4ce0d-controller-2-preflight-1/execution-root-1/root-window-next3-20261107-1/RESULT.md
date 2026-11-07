# 61 后三组测量结果

产品 `01b4ce0d593543a70d7c121e54b92dca05ebcc98`，receipt HEAD `03e330fe5508642eececf34a3b7c36aabe9f96d0`。三个精确 baseline 均 PASS，新增 3 个原位点 K、2 个实际编译 INVALID。61 还余 7 组、12 点未测。[源适用性、receipt 和原件 SHA 索引](source-applicability.json)

| 组 | 基线 | 单点结果 |
| --- | --- | --- |
| wire-second | 真实 Pi 完成首个 edit 步骤后，step 1 被接纳。[审计](../wire-second/baseline.audit.json) | rm53 把 step 1 当成首请求并被重复检查拒绝。r35 在首步结束后仍保留 `in_step`，同样拒绝 step 1。两点均观测到 `Some(false)` 并命中业务断言。[rm53 比较](../wire-second/rm53.comparison.json) · [r35 比较](../wire-second/r35.comparison.json) |
| wire-repeat-first | 测试通过真实控制 socket 显式重放首请求，宿主拒绝重放，原缓冲审批完成一次真实写入。[审计](../wire-repeat-first/baseline.audit.json) | rm55 接纳重放，实际 `tool_step` 登记出现重复键缺口，原写入未发生。接纳断言失败。[rm55 比较](../wire-repeat-first/rm55.comparison.json) |
| wire-total-decision | 真实读取完成，模型收到 marker。[审计](../wire-total-decision/baseline.audit.json) | rm56、rm57 的实际 E0004 分别指出缺少 `Some(true)` 和 `Some(false)`，测试均未启动。分类为 INVALID_COMPILE，计 0 K。[rm56 编译审计](../wire-total-decision/rm56.audit.json) · [rm57 编译审计](../wire-total-decision/rm57.audit.json) |

每个 baseline 和 K 均有当前实际测试二进制 SHA 与正常资源审计。所有八份 receipt 均绑定各组原字节租约、固定 scope 与实际完成事件，wrapper 干预信号为 0。组间按 root 签发的原字节切换租约，三份原件各保存在组目录。[wire-second 租约](wire-second/root-authorization.raw.json) · [wire-repeat-first 租约](wire-repeat-first/root-authorization.raw.json) · [wire-total-decision 租约](wire-total-decision/root-authorization.raw.json)

五次单点运行后均核对全部 339 个 baseline 源文件的字节、大小和 mode。各恢复记录引用对应组的适用 PASS。三个组结束时均恢复原 sealed false binding。

窗口于 2026-11-07 03:44:21.552317 UTC 交回。最后检查记录 0 个 Rust 构建进程、0 个共享 target 句柄、短临时目录为空、可用空间 5,647,044,608 bytes，执行 gate 为 false。[释放检查](wire-total-decision/release.json)
