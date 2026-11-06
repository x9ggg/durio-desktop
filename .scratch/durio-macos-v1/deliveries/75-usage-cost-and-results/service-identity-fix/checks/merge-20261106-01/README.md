# 75 稳定服务身份修复整合

来源 `27bc7720b38517a2022402a120ef6506ffdce4bd` 保持原引用；在 `codex/p1-merge-75-service-identity` 正常合并 integration `9789d4307a7756aefef1ed37b8b4ae945652bb72`。合并提交 `c5b68c019ebaa610bba5b72c79e694c4474c054c`，tree `1592c3b4fc92d5b8bcc1a2cead8d2162822b8d27` 与启动前固定暂存树完全相同。没有冲突。

唯一共同修改文件 `runView.ts` 组合 75 的服务身份事实与 71 的 usage 来源函数；三份函数体分别与来源原字节相同。75 独有 634 路径和 integration 独有 213 路径原字节保留，含 59 open、71 closed 及 README／SYNC／map 最新记录。原 34 条迁移保留，稳定服务身份为 M35；控制协议 v11，app 三类型及生成 TypeScript 与 75 来源一致。

检查与证据：

- [source-audit.json](source-audit.json)、[merged-delta-audit.json](merged-delta-audit.json)、[view-function-reuse.json](view-function-reuse.json)：来源、迁移、函数和合并增量绑定。
- [prior-evidence-audit.json](prior-evidence-audit.json)：原审计归档 391 文件、22 份 receipt 的 66 个产物及原第三次 fullhook 日志／输入绑定 SHA256 一致。历史失败、RED、偏差与原始回执不改写。
- [run-view](run-view/receipt.json)：组合视图 35/35 PASS；[typecheck](typecheck/receipt.json)：工作区类型检查 PASS。之后未机械重跑；正常 hook 内按项目必需范围再次执行。
- [protocol-gen](protocol-gen/receipt.json)／[protocol-check](protocol-check/receipt.json)：PASS，生成文件字节未改变。
- [fullhook-result.json](fullhook-result.json)：正常 `git commit` 直接触发原生 hook，完整 `pnpm check` 自然退出 0；Rust 904/0/22（Desktop 775/0/18），Node Desktop 326、Gateway 48、脚本 106 全部通过。未用 evidence runner 包裹提交。原始输出 [pre-commit.txt](pre-commit.txt)，39 个源文件同时等于启动索引、结束工作文件和合并提交。

本次通过不解释或关闭 59 的旧 EPERM 失败。75 原生 UI 未新增观察；未执行 GUI、真实模型、Keychain、签名、证书、TCC、默认数据区或远端动作。整合检查完成后释放 Rust 窗口，76 后续仅合并已有文档／计划脚本，复用仍适用结果。75 仍为 open，待 68 的依赖整合；本轮不关闭，接受／关闭由协调者另行核对。
