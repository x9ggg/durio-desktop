# 模型发送边界评审修复

本地产品提交 `5b54693f412e68bc4643c8a935c1feb1d80db52b`，tree `f8de833d7208a2b688e3a8aa9a99d92a18d4b21e`。工作树 `codex/p1-review-fix70-send` 从 `5d049b58` 起步，在含缓冲／退出 M38 和 Verification 修复的 `b1943e47` 上提交产品。归档合入 51 q2 纯档案固定点 `ccf3f654`，产品字节一致。对应 Spec 7–8、Standards 4，69／70／71 保持 open，等待串行整合和受影响独立复审。

## 修复

- 同一凭证引用的写入与发送登记共用顺序。保存先到时，首发和重试重新读取并按实际材料脱敏。已登记的 Attempt 继续按当次凭证收尾，包括轮换后到达的旧响应。
- M39 为每次已登记发送保存非秘密凭证观察版本，与发送时刻一起入账。宿主连续观察到同一引用的同一材料时共用版本。外部凭证变更由后续读取发现，重启按新宿主的观察重新标识。旧 Attempt 保留空版本。服务和计价作用域沿用既有服务 ID。
- 重试仍属于原 ModelRequest，实际传输正文与首次一致。重试按当时已知凭证重新脱敏，新 Blob 元数据和 Attempt 在同一事务登记。首次记录保留当时的观察。
- 上游首个 3xx 记录为 HTTP 错误，状态及正文交回 Provider，Trace 保留脱敏后的首响应头。中继停止跟随重定向，交回的 3xx 去掉 Location。

## 验证

- 原候选实际 7 项业务 RED、1 项派发先到正控。307 使首 HTTPS 端点实际接收三次 POST，308 使另一个 HTTPS 端点实际收到业务正文。独立的 retry RED 在正确新授权及相同正文后检出旧脱敏记录复用。首 308 的夹具崩溃和首局部 RED 的缓存编译失败按各自原因保留。 [原始 RED](raw/red/receipt.json) · [308 补验](raw/red-308/receipt.json) · [输入审计](raw/red-source-audit.json) · [局部 RED](raw/red-retry-record-2/receipt.json)
- 组合 Rust 定向 LLVM 91／91，含真实 M38→M39 升级、发送边界、Stop／取消退出／Force、持有响应与真实记录收束。独立 Node 73／73。39 个改动函数实测 CRAP 最高 9.0，Dryer 只列既有命令重复。窄变异为 Rust 一个有效 K、Node 一个有效 K、一个对非空 UUID／NULL 等价的存活。 [Rust](raw/green-combined/receipt.json) · [Node](raw/node-views-on-b1943/receipt.json) · [CRAP](raw/crapper-changed-combined.txt) · [Dryer](raw/dryer-combined-0.8.txt) · [Rust 变异](raw/mutator-rust-credential.txt)
- 首次普通 hook 的唯一业务测试失败来自夹具只禁写 Blob 根目录，已有分片仍可写，实际缺口发生在响应。两处共用夹具改为冻结根和已有分片，用 Drop 守卫在作用域退出及 unwind 时恢复原权限。定向 2／2，生产源码一致，复用此前覆盖和变异。 [首次 hook](raw/full-hook.txt) · [权限实验](raw/trace-gap-fixture-permissions.txt) · [最终夹具定向](raw/trace-gap-fixture-scoped-green/receipt.json)
- 最终普通 `pnpm check` hook PASS。Desktop Node 405、Gateway 48、Node fixtures 131，Rust workspace 1042 通过、25 ignored，其中 Desktop Rust 910 通过、21 ignored。普通账户 home 正控通过。实际平台源、链接 extern 和已执行二进制哈希随回执保存。 [最终 hook](raw/full-hook-2.txt) · [产品绑定](raw/final-product-binding.json) · [资源释放](raw/release.json)

本轮验证范围为合成凭证库、本机 HTTP／HTTPS、受控宿主入口与测试进程临时 CA。票 69 已接受的真实 Keychain A／B 按原范围引用，本轮新增的竞争证据来自合成入口。票 70 Q4 时限仍按既有裁定。详细失败、资源与来源记录见 [LOG](LOG.md)。
