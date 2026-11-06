# 64 受控 session 与 errno 分类补测：独立整合

fresh Codex merger 在已交回且 clean 的源工作树创建 `codex/p1-merge-64-isolated`，保留源分支 `codex/p1-fix-64-isolated-session` 的最终 ref。源最终提交为 `479542a85005da6f6a7dc69ebb70a80950d8aea4`，代码提交为 `d5c0920e68a43c66c2a50fd456271460bcb7b9ba`，共同基线为 `fcf0edca41ed2eb68110fc48cdb3251eed3a45ac`。

## 整合结果

- integration 原 tip：`91d971ece35db81e9ba3aec8eb1567c490bdccad`。
- 合并提交：`ace01f1caf119db9273da22e2475a515d8ba1ff5`；父提交依次为源最终提交与 integration 原 tip。
- 合并暂存树与提交树均为 `e1676c0f7f8de44447b105128169ecdae03ae11d`。
- integration 相对共同基线只有 66 份 measurement 归档新增；本次合并相对源候选只有这些归档，无产品、依赖、配置或公共接口交叉变化，无冲突。
- 没有新增迁移或协议变化；README／SYNC 与双方原始证据保留原字节。64 保持 open，整票接受和关闭交协调者。

## 复用检查与独立核对

[只读核对结果](source-preflight.json)验证源 bundle manifest 的 150 份文件 SHA／长度、16 份回执的原始产物哈希及输入前后稳定性、3 份标准 KILLED 报告的 baseline／mutant 绑定，以及正常完整 hook 的 256 个产品输入。源输入逐份与代码提交原字节一致。代码放行暂存树与提交树同为 `8882c015f6d5eb54e04846be78bdbc4d55ebbde3`。

源代码正常完整 `pnpm check` 原始输出复核为 PASS：Rust 898 passed／0 failed／22 ignored；前端 324、Gateway 48、脚本夹具 106 passed。ignored 不计通过。产品、输入、依赖、配置与检查环境仍适用，本次只复用该门禁，未重跑产品检查或申请 Rust 窗口。

本次 `git commit` 直接触发正常 `.githooks/pre-commit`，未绕过 hook、未包装进 `check:evidence`。66 份暂存文件均为归档；文档 hook 原始结果为 `SKIP`／`no maintained content to check`，退出 0，3 份归档 Markdown 为 excluded，维护文档零选中。该 SKIP 不冒称文档格式通过。[开始绑定](merge-start.json)、[原始 hook](pre-commit.txt)及[提交回读](merge-result.json)保留。后续纯记录提交仅归档本目录。

## 证据边界

75 首次 EPERM 的具体成员 PID 未知，不推断身份。ambient-before 的 PASS 不当作 RED；首次 canonical symlink 未执行仍保留 INVALID。ESRCH 两个 K 证明真实信号调用者共用的纯 mapper 分类，不声称向 OS 缺 PID 发送过信号；旧存活矩阵和限定解释保留原字节。

没有虚构 Co-Authored-By；未推送、未写 GitHub、未合主线、未删除任何 worktree／分支或缓存。未运行 GUI、真实模型、Keychain、签名、TCC 或默认宿主数据操作。无新产品失败或未解决的整合冲突。
