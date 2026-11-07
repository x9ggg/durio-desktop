# 69／70／71 模型发送边界修复整合（2026-11-07）

[Spec 7–8](../../deliveries/p1-coordinator/review-7dfd-20261107/spec.md) 与 [Standards 4](../../deliveries/p1-coordinator/review-7dfd-20261107/standards.md) 的修复和原件已本地整合至 `codex/p1-remaining`。[69](../../issues/69-model-settings-keychain.md)、[70](../../issues/70-model-send-policy.md) 和 [71](../../issues/71-history-and-trace.md) 保持 open，待受影响独立复审。

- 同一凭证引用的写入与最终发送登记排序。保存先到时，首发和重试按实际凭证重读及脱敏。已经登记的发送按当次凭证收尾。
- M39 记录每次实际发送的非秘密凭证观察版本，旧 Attempt 的该值为 NULL。重试属于同一 ModelRequest，按当次材料脱敏后的 Blob 元数据和 Attempt 同事务登记。
- 中继禁用上游自动重定向。Trace 记录脱敏后的首响应头，Provider 收到首响应的状态和正文，转交的 3xx 去掉 `Location`。[实现与原始证据](../../deliveries/70-model-send-policy/review-7dfd-20261107/RESULT.md)

## 固定来源与操作

- 集成起点 `c090d906f7a93bba0737f1b1b920216b30375a2d`，tree `94edb6e99eda14df7792ebdb10d0ba743c4851cd`。来源 `codex/p1-review-fix70-send` 固定在 `0613960bda3848958c3a2bca3d18ce754fdbc53d`，tree `7d93e5c339f366c305b09232d316e2dfb3c0485f`。两树初始干净，共同祖先 `ccf3f654d9e9550afb3add8f421b937724541e2b`。
- 从来源固定点建立独立 sparse 工作树 `codex/p1-merge-70-review-send`，仅物化产品、相关文档和证据。把 INT 的 29 份纯协调档案合入，双亲提交 `6eb25403d3c34d8a4950f045e89a16ca3fbf681e`，tree `8b3785fe10a9b7bb0f13dec33f3e480fb34df51b`，与 Git 合并预演及独立并集相符。普通 pre-commit 返回 `SKIP`／exit 0，暂存内容仅含规则排除的协调档案。记录提交通过普通文档钩子，INT 以 `--ff-only` 推进。
- 进入 INT 的产品变更涉及 21 个路径。组合树全部 375 个非 `.scratch/` 路径的 Git blob、执行位及实体字节与实测产品 `5b54693f412e68bc4643c8a935c1feb1d80db52b`、tree `f8de833d7208a2b688e3a8aa9a99d92a18d4b21e` 相同。246 份来源交付原件逐份核对 Git blob、SHA-256 和权限（56 份 `0600`、183 份 `0644`、7 份 `0755`）。[候选静态核对](candidate-audit.json)
- 文档检查依赖使用 APFS `clonefile(2)`。Node v26.13.0 与锁定 SHA 相符，Prettier 3.9.10 的 57 份文件与私有克隆一致。按仓库格式入口检查 README、SYNC 和三张责任票。[文档检查](docs-check.json)

## 复用的检查与适用范围

- 复用固定产品的普通 `pnpm check`，退出 0。Desktop Node 405、Gateway 48、Node 夹具 131，Rust 1,042 通过／0 失败／25 ignored，其中 Desktop Rust 910 通过／21 ignored。普通平台的账户 home 正控通过。实际链接记录与当时执行的二进制摘要随原件保存。[普通 hook 原文](../../deliveries/70-model-send-policy/review-7dfd-20261107/raw/full-hook-2.txt) · [产品绑定](../../deliveries/70-model-send-policy/review-7dfd-20261107/raw/final-product-binding.json)
- 离线核对 14 份回执和 42 份计划／stdout／stderr 摘要。组合 LLVM 91 项通过，209 份输入只有后来修正的测试专用权限夹具与最终产品有差异。最终夹具 2 项通过且 209 份输入相符，Node 定向 73 项通过且 14 份输入相符。保留首轮普通 hook 的单个夹具失败及首轮 308 夹具失效、局部 RED 的缓存编译失败。改动的 39 个函数 CRAP 最高 9.0，质量记录保留 Rust 和 Node 的有效窄变异及等价存活。[LLVM](../../deliveries/70-model-send-policy/review-7dfd-20261107/raw/green-combined/receipt.json) · [最终夹具](../../deliveries/70-model-send-policy/review-7dfd-20261107/raw/trace-gap-fixture-scoped-green/receipt.json) · [实施日志](../../deliveries/70-model-send-policy/review-7dfd-20261107/LOG.md)
- 新增回归证据来自合成凭证库、本机 HTTP／HTTPS、受控宿主入口和测试进程临时 CA。历史真实 Keychain A／B 与原生结果按原范围引用。本轮新增检查为静态整合核对和维护文档检查。
