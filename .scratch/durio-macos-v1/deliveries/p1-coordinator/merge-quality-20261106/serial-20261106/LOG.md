# 串行整合日志

- 确认 integration `53d57777a195e6f1924ca6bcd086ab0056dea18e` 干净，合并树 `2d074dfe5ea73c8c400b0c964f14770ff9e5f812` 仅原 audit 目录未跟踪；无进行中 merge、无冲突索引。
- 已读取 implement-spec、ub-mode、code-review、项目 tracker/domain/research/testing 和 merger brief；旧简报的虚假 CoAuthor 与机械重跑要求由当前指令明确覆盖。
- 对原 source-audit 所列来源 git blobs 重新核对 SHA-256：39 receipt、111 receipt artifact 原样；保留 50 的 SOURCE_CHANGED 流程违规与全部首失败，不重跑适用的来源检查。
- 等待 root 的 Rust/fullhook 窗口；使用 50 树现有 target 热缓存，普通 hook 启用，4/0/2 串行。
- 顺序：integration → 50 合并分支，再 71、68、76；每次正常 merge/commit，最后唯一 integration 快进。
- 首个普通 merge（integration → 50）无冲突；暂存树 `f26385be368776f976b43db494e48315b3867dd6`，64 三个源码／测试文件与 integration 原样一致，README／SYNC 及 59／63／64／72 决议保留。
- `git diff --cached --check` 的全范围输出只命中已入集成的原始 stdout／diff 归档空白；受维护文档及三份产品源码的定向 whitespace 检查通过，不改原始材料。
- 静态核对 76 的 `mv -n` 发布边界后，导出固定 `c71237c9` 的原脚本，在两个纯合成临时目录场景运行实际入口。`76-late-directory-probe/red/receipt.json` 保留首有效失败：哈希中新建 directory／directory-symlink 都使脚本 exit 0，并在受保护目录写入临时清单；两项目标断言均失败。原 source 分支与旧 12 项通过材料不改。已交协调者 fresh 修复，76 暂不接入；50／71／68 继续。
- 准备普通 git commit 捕获器，只保存正常 hook 原始 stdout／stderr、前后源码哈希与暂存树／提交树绑定；不会将 commit 封装为 check:evidence。
- 首个普通 merge commit `2a2a33cd796f7d91cff89de99b277db109187d7b` 成功；完整正常 hook PASS，256 源码输入前后一致，提交树精确等于暂存树；原始输出在 `01-commit-integration/`。
- 71 仅票据元数据／追加记录两处冲突；保留精确 agent／branch 认领、来源 Assignee 原文、双方认领与完整 Quality repair 首失败历史。产品 `runView.ts` 与 `48a5fe95` 逐字节相同；定向文档格式化通过。普通 merge commit `aa4fad01f47d9637fcc7341ca9e649e036e37de3` 的完整正常 hook PASS，256 源码输入前后一致，tree `1246a20fc749a19b7bd61b8b8b618d820c3da7a1` 与暂存一致；原始输出在 `02-commit-71/`。
- 68 标准 merge 无冲突，两个 verificationView 文件与来源逐字节相同；71 产品及 10 个 integration 保护路径原样，68／71 保持 open，新增迁移／协议变化均为 0。
- 68 首次普通完整 hook 实际 FAIL，未生成提交：frontend 326、Gateway 48、工具夹具 106、desktop 769／18 ignored 通过；最终 supervisor 29 通过／1 失败。`a_background_writer_that_ignores_the_stop_is_killed_after_the_grace_while_the_leader_is_held` 在 :434 得到 EPERM 派生的 Pending，预期 Collected forced=true。256 源码输入稳定；当前 HEAD aa4fad01、MERGE_HEAD 10246242、stage 2089bb6e 安全保留。
- 三轮 hook 的 Rust 范围输入相同；前两轮该例通过，第三轮失败，不能以此前通过覆盖首失败或推定原因。原始 stdout／stderr／result 哈希复核一致。只读 exact argv／本树 supervisor 路径后审计 0 候选，不推出全机无孤儿；未发任何信号。已按协调要求停止，不改 Rust／夹具，不运行定向或全量重试。
- 协调者要求先交付已 PASS 的 50／71：将 68 完整暂存树 `2089bb6ed276644dfbeec50afbda7f7569332c6e` 固定到 `refs/codex/merge-quality/68-prepared-20261106`；67 个暂存路径均与 `10246242` 来源逐字节相同，工作区无额外手工源码改动。保存精确 binary/full-index diff、MERGE_HEAD／MERGE_MSG／MERGE_MODE／ORIG_HEAD 后，正常 `git merge --abort` 成功。原未跟踪审计的全部文件及 SHA-256 保留；source68 ref 不变。回到已 PASS 的 `aa4fad01`，68 未进入产品历史。
- 交付源码绑定核对：50 的44条路径均原样，71 的102条中仅issue元数据按记录合并，其余101条原样；source50／71是候选祖先，source68／76不是。四个原source ref不变，10个integration保护路径原样；当前非归档产品diff仅editor测试与runView两份，0迁移／协议变化。所有三轮正常hook原始hash仍吻合。将此次准备、两轮PASS、68首FAIL、76真实RED和操作日志做纯docs归档；最终捕获在仓库外保存以保持树干净。
