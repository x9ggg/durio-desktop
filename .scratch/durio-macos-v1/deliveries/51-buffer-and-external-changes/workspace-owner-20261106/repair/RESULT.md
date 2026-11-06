# 51：Workspace owner 修复交付

旧标签在切换 Workspace 后继续编辑、保存草稿或丢弃时，草稿仍归原 Workspace。标签在打开／恢复时保存明确 owner；重新读取和改名保留 owner，另存成功的新标签归另存请求所属 Workspace，旧草稿只从原 owner 删除。

分支为 `codex/p1-fix-51-workspace-owner`，独占树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-51-workspace-owner/Durio-desktop`。从 `21cfa624` 开始，按协调者指令已正常 fast-forward 到集成 `44e162b2`，所有实现 WIP 保留。代码及首批原始记录已正常 hook 提交为 `0ac2dbd645e5f958e030666a19ed5a14617d460f`；本次只补归档收尾。票保持 open，整合／关闭交协调者。

## 行为与边界

- 打开、恢复、损坏草稿删除及发送决定按受理时的 Workspace 选择代数处理；离开再回来也不采用旧请求。跨选择的迟到打开／恢复不导入旧标签，不覆盖当前恢复说明。
- 现有 buffer 的异步保存、草稿确认、磁盘核对及改名迁移按 owner、generation 和文件实例验证；同路径新标签不能继承旧回包、旧快照或旧草稿标记。
- 发送门控只处理当前 Workspace 的未保存缓冲；宿主门控必须匹配请求的 Workspace 和实际 buffer，逐文件等待后重新核对选择。未匹配／失效时保持等待，不代选。
- 另存已成功但选择、buffer 身份或编辑状态已变化时，说明已写出的实际路径／较早内容，保留当前缓冲和草稿。稳定完成时先同步建立新 owner 的标签，再等待删除旧草稿，后来的 Workspace 选择不重新归属新标签。
- 不自动切换 Workspace、保存、丢弃或关掉所有标签；没有新增跨项目恢复界面。inactive Workspace 的显式保存继续受 `Editor::save` 当前 root 保护，文件位于实际 Workspace 之外时仍被 `OutsideWorkspace` 拒绝，没有改协议或放宽宿主写边界。

## 验证

| 范围             | 证据与结论                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 最初缺陷         | 父目录 `checks/integrated-red`、`repro.test.ts` 原样保留；本树现有 bench 的 [01-owner-red](checks/01-owner-red/receipt.json) 精确 1 FAIL → [GREEN](checks/01-owner-green/receipt.json) 1 PASS，put/drop 从错误 w2 恢复为原 w1。                                                                                                                                                                                                                                  |
| 在途与门控       | [02](checks/02-open-red/receipt.json)、[03](checks/03-recovery-red/receipt.json)、[05](checks/05-async-owner-red/receipt.json)、[06](checks/06-gate-rename-red/receipt.json)、[10](checks/10-cross-boundaries-red/receipt.json)、[13](checks/13-save-as-edit-red/receipt.json) 保留真实失败及对应 GREEN；覆盖迟到读／恢复、同路径新 buffer、另存、改名和发送／宿主门控。                                                                                         |
| 当前前端         | [14-final-frontend-coverage](checks/14-final-frontend-coverage/receipt.json) 实际 353/353 PASS；[typecheck](checks/14-final-typecheck/receipt.json) PASS。                                                                                                                                                                                                                                                                                                       |
| 实际持久化与恢复 | [04-cross-layer-green](checks/04-cross-layer-green/receipt.json)：pinned Node 运行真实 `followEditor`，收集实际 put/drop 请求，Rust 按序交给真实 `Buffers`／`CoreStore`，释放并重开核心库后原 Workspace 只恢复最新保留草稿、显式丢弃不复活，另一 Workspace 无外来草稿，两个磁盘文件不变；inactive save 仍被拒绝。最终 Node 源的 [15-final-cross-layer](checks/15-final-cross-layer/receipt.json) 同一入口精确 1/1 PASS，实际重新编译 28.25s、运行 0.20s。        |
| 相关宿主回归     | [Buffers](checks/04-buffers-regression/receipt.json) 19 passed／1 ignored；[Editor](checks/04-editor-regression/receipt.json) 39 passed／2 ignored；没有生产 Rust 变化。                                                                                                                                                                                                                                                                                         |
| 质量             | 当前 TS 全文件实际 CRAP 最高 9.6，本轮函数最高 9.3；dryer 0.8 无候选。有限实际 mutator 最终 15/15 KILLED；手工当前 17 点为旧 15 个未变函数按 SHA 复用及新 2 点有效 KILLED。详见 [QUALITY](QUALITY.md) 和 [源码／复用核对](checks/final-source-audit.json)。                                                                                                                                                                                                      |
| 项目必需流程     | 正常 `git commit` pre-commit 的完整 `pnpm check` 前两轮因共享平台缓存失败，原件见 [首次](checks/16-normal-code-hook-1/result.json)／[第二次](checks/16-normal-code-hook-2/result.json)；单包缓存修复后完整 workspace 实际变体精确账户对照 PASS，第三次正常完整 hook 已 PASS（[原始结果](checks/16-normal-code-hook-3/result.json)），Node 353／48／106、Rust 923 passed／0 failed／25 ignored；协议、格式、typecheck、Clippy 均通过，不以 Node／定向 Rust 替代。 |

本轮一次另存夹具漏掉新模型 `loaded`，导致首轮第四项并未真正发出新 put；该首 RED／GREEN 失败保留，不作为该位点有效证明。修正后对精确原始 HEAD 的普通独立源码副本另获真实 owner FAIL；首次副本缺运行时依赖的 INCOMPLETE 也保留。首全回归暴露的成功保存／合法 verify reload 误判与类型夹具漏字段均修正，原失败未覆盖。一次 coverage 计划 argv 下标错误的 INCOMPLETE 原样保留。变异首轮 14 KILLED／1 SURVIVED 保留，补实际同 Workspace 新 buffer 行为后复核全部杀死。

## 73 交叉与限制

合并清单见 [INTEGRATION-73](INTEGRATION-73.md)，操作及原因见 [LOG](LOG.md)。本轮没有复制 73 的 draftTask 队列或退出流程。

跨层证据是前端真实请求的顺序回放及真实库重开；没有启动完整 `Host`、Tauri 或原生 WebView，不代表原生用户验收。全部数据为新建合成临时目录；未读取、stat、列出或打开真实默认开发 data/cache，未触及真实模型、凭证、Keychain、签名或 TCC。未 push、主线合并、写 GitHub、关闭票或清理其他工作树／缓存。

首完整 hook 的 `workspace_roots` 对照读到 73 原生测试壳的合成 HOME。实际失败 binary／3个 rlib 含该 literal，而当前源码、环境无替代。已保留 gzip 原件、SHA 和实际临时 patch；仅更新本树原源码的 mtime 强制重编，内容与 Git 均无差异。账户对照 [16-cache-fixed-platform](checks/16-cache-fixed-platform/receipt.json) 精确 1/1 PASS，新执行文件不含该 literal。前述 scoped Buffers／Editor 夹具显式使用合成 HOME，不调用被替代的 `user_home`；最终正常候选以修复缓存后的完整 hook 为准。没有据此修改或跳过平台测试。

仅 touch 源 mtime 的方案不足：单包精确运行选中正确 d88e 变体，但第二完整 hook 仍使用与首失败同 SHA 的污染 ae4ee 变体。协调者在审阅只读 dry-run 后明确批准仅清理 `durio-platform` 的 2992 文件／105.5MiB；执行前确认无 Rust／平台测试进程或该 target handle，所有污染原件及哈希保留。随后 [完整 workspace no-run](checks/17-workspace-no-run/receipt.json) 编译通过，Cargo JSON 选择的实际测试二进制与全部现有 platform rlib 均无合成 HOME；[同一实际变体账户对照](checks/17-actual-workspace-account-2/receipt.json) 1/1 PASS。外部 binary 的前后 SHA 单独绑定，runner 输入为本树 binding JSON；首个企图将外部 executable 列入 inputs 的计划拒绝也保留，没有当作已执行测试。

最终核对：[18-final-audit](checks/18-final-audit/result.json) 证明正常 hook 的暂存树与代码提交树完全相同，六份源的工作区／提交／冻结 SHA 一致；完整 hook 的账户对照与前端→CoreStore重开用例均实际通过，同一 workspace 平台执行文件 SHA 与 no-run绑定一致，全部当前平台 rlib 无合成 HOME。正常平台执行文件另存 gzip 原件；两个失败 full、touch 不足、单包 clean 授权与实际动作全部保留。Rust 进程及 target handle 均为空，窗口已正式释放，之后只做归档文档提交。验证只涉及新建合成记录，未检查或迁移真实既有草稿。
