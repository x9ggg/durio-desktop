# 51 Workspace owner 修复独立整合核对

结论：来源与证据核对通过，已从固定集成 `44e162b285f8879ac50d7baf04ca60cf0b362cf1` 正常 fast-forward 到 `6c57712f00d85c6a5511920d9d30f32230c7ef32`。51 保持 open，等待协调者核对关闭；73／74 认领未改，父规格 47 及原 18 行验收未改。本报告不代表整个 P1 已接受。

## 精确身份与范围

- 独占集成树：`/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop`；本轮 merger 分支 `codex/merge-51-workspace-owner-20261107`，文档归档后正常 FF 回 `codex/p1-remaining`。
- 只读来源树：`/Users/nineofour/.codex/worktrees/durio-p1-fix-51-workspace-owner/Durio-desktop`，分支 `codex/p1-fix-51-workspace-owner`。起始 HEAD 与 clean、分支创建原始输出见 [01-preflight](01-preflight.json)。本轮不改来源树或来源分支。
- 来源父链精确为 `44e162b2 → 0ac2dbd645e5f958e030666a19ed5a14617d460f → 6c57712f00d85c6a5511920d9d30f32230c7ef32`。代码树和正常完整 hook 的暂存树均为 `e608a7f62997c91fda4e986d3d6df7383b3ff5c1`；来源最终归档树为 `fe8c55015b214bc13027e601548bc912bf7aca34`。最终 13 项变化只在本轮 repair 归档内。
- [完整差异清单](02-source-audit/source-change-manifest.json) 共 552 项：546 份新增归档、一份新测试 fixture、五份修改的源码／测试。六个产品路径及 SHA 见 [独立审计结果](02-source-audit/result.json)，产品完整差异见 [product.diff](product.diff)。没有生产 Rust、Host、协议、迁移或写权限变化。

## 保留与合入后身份

[保留核对](02-source-audit/preservation.json) 比较全部 Git tree 条目；旧集成 20329 项中，仅五份声明的既有源码／测试改变，其余 20324 项的 mode／Git blob 原样保留，没有删除。旧票据、各轮交付和历史 FAIL／INVALID／SURVIVED 均在；新来源文件逐份核对工作区原字节与固定来源提交 blob。父 47 全文 SHA-256 为 `30f281b1bbdc715968c1c439879cf7b6e97aa7ef0daae547941f8da3a758f564`，全文未变因此包含原 18 行验收未变。

[正常 FF 原始记录](04-source-ff/result.json) 证明合入后 tracked tree 精确等于来源最终树，无冲突、无 merger 产品修改。最终归档只追加本目录及 README／SYNC 当前事实。合入后的产品清单、检查输入及原归档保持性见 [05-post-integration/result.json](05-post-integration/result.json)。产品身份按仓库 `affectsProductChecks` 规则定义，清单及 SHA 单独保存，避免把归档提交树误称为产品代码树。

## 检查与质量证据

- [normal-hook3 绑定](02-source-audit/normal-hook3-binding.json)：实际 `git commit` 退出 0，原始 stderr 末尾为正常 hook 的 `pnpm check` PASS，重新解析得到 Node 353／48／106、Rust 923 passed／0 failed／25 ignored；账户 HOME 对照与真实 frontend→CoreStore 用例均确实执行通过。`started/result/stdout/stderr` 四份文件逐字节与来源最终 commit blob 相同，另保存独立 SHA 和 [原始副本](original/manifest.json)。交接中的 `hashes.json` 路径是协调者确认的笔误；本轮没有补写或追认来源回执。
- [55 份 receipts／165 份 artifacts](02-source-audit/all-receipts.json) 的原始哈希与归档 plan 均有效。最终 coverage、typecheck、跨层、完整 workspace no-run、精确账户对照的 inputs 前后相同，且每份当前输入与来源字节相同；所有指定用例实际 passed，见 [输入适用性](02-source-audit/current-check-inputs.json)。
- 真实跨层用例通过 pinned Node 执行 `followEditor`，按序把四个实际 put／drop 请求交给真实 `Buffers`／`CoreStore`，释放并重开库。断言原 Workspace 只恢复最新保留草稿，明确丢弃不复活，另一 Workspace 无外来草稿，两个磁盘文件不变；inactive save 仍为 `OutsideWorkspace`。这是合成临时记录上的跨层顺序回放，没有完整 Host／Tauri／原生 WebView 启动或用户验收。
- 当前 353 项前端覆盖率与最终源输入一致。实际 crapper 全文件最高 9.6，本轮函数最高 9.3；dryer 0.8 无候选。Rust 只有测试与支撑新增，没有实测 Rust 插桩覆盖率的声明。
- 有限实际 mutator 的最终 15／15 KILLED 仅限已选 owner／epoch 位点，不宣称全部 375 候选。旧手工 15 点按未变函数精确文本 SHA 复用，SaveAs 新两点另有当前基线／失败／恢复证据。[本轮只读 compare 复核](03-compare-audit/result.json) 重解析全部 18 份历史手工比较，均与原报告相同，包括同失败目标诊断和 receipt SHA；其中旧 SaveAs 一点只保留历史，当前适用共 17 点。未重新执行测试或变异。

## 首失败与平台变体

[历史保留清单](02-source-audit/history-preserved.json) 含 24 PASS、28 TEST_FAILED、2 INCOMPLETE、1 COMMAND_FAILED receipts，及两个正常完整 hook FAIL、计划拒绝记录；最初无效另存夹具、覆盖计划错误、14 KILLED／1 SURVIVED 及后续修正均保留。TEST_FAILED 不自动等于有效 RED，适用解释沿用来源报告。

[平台原件核对](02-source-audit/archived-platform-binding.json) 独立解压四份污染 binary／rlib 归档，SHA 与原诊断一致且包含合成 HOME literal；正常 binary 归档 SHA 与完整 workspace no-run／精确账户对照／最终审计绑定为 `e96c033b7968b7f64bd62f78d268dc0104008a313fec2cc184f6cab4a1b902b3`，不含该 literal。只 touch 源 mtime 不足、第二完整 hook 仍选污染变体、协调者批准的单包 clean 与前后记录全部保留。本轮只读这些已归档原件，没有访问任何 live target；正常 rlib 的陈述是来源当时审计证据，未冒称本轮重新观察。

## 73 交接与本轮验证

[INTEGRATION-73](../repair/INTEGRATION-73.md) 原样合入，并保存 [原始副本](original/INTEGRATION-73.md)。73 继续核对 draftTask 串行、受理时 owner／epoch／generation／file／snapshot、SaveAs 先同步采用再等旧 drop、rename after 身份、close／quit revision／EOL 屏障。51 owner 修复不能放宽宿主当前 root 保护。队列或冲突解决改变后，73 必须对受影响输入提供交叉证据；本轮不宣称其退出整票完成。

产品、依赖、配置与最终来源相同，无产品冲突，因此复用仍适用的正常完整检查。本轮只有只读归档审计、既有 compare 重解析、README／SYNC 文档检查和正常 docs hook；没有 cargo、rustfmt、full hook、native、真实模型／凭证／Keychain／签名／TCC、真实默认 data/cache（含 read／stat／list／open）、target 操作、push、主线合并或 GitHub 写入。来源和旧工作树／缓存原件均保留。

文档检查回执见 [06-documents/receipt.json](06-documents/receipt.json)。最后正常文档提交及集成 FF 的原始输出／输入树绑定保存在本轮预先新建的本机目录 `/var/folders/2z/sxns83r94vl0_5wj2vtzwf800000gn/T/durio-merge51-owner-final-20261107-y11mmmxn`；该输出发生在提交完成后，独立保存以避免把捕获中的输出冒称该提交输入。最终 HEAD、clean 和来源未变以该目录 `final.json` 及协调者最终回读为准。
