# 51 模型身份修复

代码已本地提交为 `b59a254dcf991c16483cfde7345e537ea5a0080f`，基于集成 `f426bf4d77005534ee259895570cd9338230eef0`；产品树 `55a476e41e16938f0e17e87464bcfcb36def57c1`。票据保持认领，由协调者 fresh merger 整合与决定关闭。本目录保留本轮全部原始结果，父目录原始 73 复现与以前 owner 修复不改写。

模型 generation 改为控制器内统一分配的生命周期身份。创建模型、编辑回调、snapshot 与选区使用同一身份；旧实例不能初始化、编辑、保存、另存、持久化或丢弃同路径的新缓冲。保存后的草稿删除与磁盘核对返回实际采用的 Tab，防止迟到完成放行重新打开的新缓冲，同时保留本次核对静默重载后的保存成功事实。改名带走缓冲时同样核对 snapshot；重建模型保留实际文本、EOL、owner 和既有 revision 规则。

有效当前基线 RED：`checks/01-current-red` 两项同／跨 Workspace 的合并状态重开；`03-old-model-red-2` 三项实际 Binding 旧编辑、snapshot 保存及选区；`06-close-snapshot-red` 旧 snapshot 授权丢弃；`07-save-completion-red` 保存后的 drop／check 两个等待窗口。相应 GREEN 与后续全前端结果都保存独立 receipt／raw／输入前后哈希。

完整 Node 前端覆盖率 `checks/18-frontend-coverage` 为 367/367 PASS，当前类型检查 `25-current-typecheck` PASS。最终实际 mutator 的 17 项固定目标、19 个选定位点全部有有效 compare KILLED；完整 367 范围的 11 个手工接口／allocator 变异全部有效 KILLED，恢复 PASS。CRAP 最高 9.6，dryer 0.8 无候选，范围与历史失败见 [QUALITY.md](QUALITY.md)。

正常 product commit hook `checks/32-normal-hook-assets-ready` 完整 `pnpm check` PASS：Node desktop 367／Gateway 48／工具夹具 125 全通过；Rust 总计 923 passed／0 failed／25 默认 ignored，其中 desktop 791 passed／21 ignored。协议、格式、类型与 Clippy 均通过。未手工预跑 full check；前两次正常 hook 分别是 28 的 pnpm 工作区安装状态入口拒绝，以及 30 的夹具 118/125 通过、7 个缺少固定 Codex 资产导致的失败，原样保留，不冒称产品或 Rust 测试结论。

29 只修复私有 APFS 安装树，保留 error 校验、offline／frozen-lockfile／ignore-scripts／clone-or-copy；锁、manifest、产品字节不变，19984 个包代码文件与 APFS 来源的当前代码逐字节一致。先行实测快照只有链接／锁／产品，未倒填安装前包／shim／元数据摘要；32 在修复后真实重验全部 Node 子检查。31 只从 74 的 `cf40cb3e` 按当前 runtime-lock 复制 8 个固定资产与许可并逐 SHA 校验，没有运行 Codex。

共享 normal target 按自身与 73 源码差异只失效 durio-desktop／durio-protocol 两个本地包，先保存 dry-run 与实际旧 worker SHA `544a8326…` 及 gzip。33 保存实际 20 个执行 binary 的 SHA／depInfo，新 desktop worker SHA `21873fcf…` 仅含本树 CARGO_MANIFEST_DIR；desktop／protocol 两个必要 executable 已 gzip 解压核对。Rust 窗口已经归还，release 证明无 Rust／target 执行者且 lsof 无打开文件。

`03-old-model-red` 是 Node strip-only 参数属性启动失败的 INCOMPLETE；首次类型适配、`verify` catch 返回遗漏、旧固定 generation 断言等实际失败原样保留。实际 mutator 的 12／14／16／19 轮保留所有存活、超时或外层终止；外部工具打印 KILLED 不能替代本仓库严格 compare。完整 suite 的某些变异会进入原夹具等待，只有有效断言失败才计 K。

没有运行本轮真实 React/Monaco/WebView、native 或真实模型，没有读取默认 app data/cache、Keychain、系统信任、签名或 TCC。旧 72 自动重开 migration 影响未知、历史 raw 哈希限制与旧 native binary 被覆盖的事实继续保留；本修复不对此作补验声明。73 尚须按 [INTEGRATION-73.md](INTEGRATION-73.md) 合并其队列和退出屏障。未推送、未合并 main、未写 GitHub，未关闭 47／76。

操作与原因见 [LOG.md](LOG.md)。
