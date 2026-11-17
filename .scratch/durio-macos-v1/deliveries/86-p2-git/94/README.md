# 94：提交历史

实现分支：`ticket/94-commit-history`。起点：`c665fb5669e56d5ffc9e404f7a846e61784f7304`。产品提交：`0a73ba82fbe112fdc25fa2870fdeea0bdf68a38b`，产品 tree：`7935fb24d34e68715bd6456a5c2c031fbeb51bce`。正常完整 hook 已通过；实现者交回时保持 open，现已由 fresh merger 同步当前 INT 并技术关闭（待用户接受），产品整合 `76047883df11f1e7432bc6057b56d27dd305f655`。合并检查、原件交叉核验与正常回收见 [MERGER](MERGER.md)。原始证据位于 `/Users/nineofour/Durio-artifacts/p2-git-86/94/`。

## 行为与接口

- `git_read::workspace_history` 是宿主读取入口；Tauri `git_history` 在后台调用它，工作目录从当前登记的 Workspace 核实。使用既有 vendored git2，读取路径不启动系统 Git 或项目程序。
- `GitHistoryRequest` 分为 page／commit／diff，`GitHistoryRead` 返回相应类型。当前 HEAD 可达的历史以拓扑顺序分页，每页至多 50 条；游标绑定原 HEAD，HEAD 变化或非法偏移拒绝续页。游离 HEAD 从该提交开始，unborn HEAD 返回空列表。
- 列表显示短 SHA、标题、作者、UTC 时间与合并提交标记。元数据保留完整 SHA；显示范围外的时间保留 Unix 秒。详情列出当前 Workspace 内主 Repository 的文件，不显示嵌套仓库。跨 Workspace 重命名在各自范围表现为新增或删除，不越过范围读取内容。
- Diff 只读保存的 Git 对象；明确标为该提交对第一父提交，根提交对空树全新增。新增、删除、重命名、类型变化、二进制与 symlink 均保留自身语义；当前磁盘与编辑器缓冲不混入历史版本。
- `GitHistoryPanel` 复用 `DiffView`，没有接受批次或 Git 写操作。列表／详情／Diff、加载及空状态、失败原因均由 `gitHistoryView.ts` 的纯视图／流程函数给出。Workspace 切换、刷新或卸载使旧读取失效，Git 状态更新会重新读取历史。

## 逐项自动验收

下表路径相对上述原始证据根。既有 P2 场景与结果文件未修改。

| 票 94 条目 | 自动证据 |
| --- | --- |
| 当前分支只读列表，短 SHA、标题、作者与时间 | `red-pages` → `green-pages`；`red-view` → `green-view`。真实 121 次提交逐 SHA 对照 Git 拓扑历史；纯视图断言显示元数据。 |
| 分页，历史多时继续加载 | 50／50／21 页、无重复与漏项；`a_full_last_history_page_has_no_phantom_next_page` 验证恰好 50 条没有多余续页；`red-flow` → `green-flow` 验证顺序追加、不重复请求、最后一页停止。 |
| 提交文件清单与第一父 Diff，根提交全新增 | `red-details` → `green-details`；`red-detail-view` → `green-detail-view`。根、新增、修改、删除、重命名与磁盘无关版本均由宿主真实仓库验证。 |
| 合并提交按第一父显示并标明 | `merge_history_includes_both_parents_but_files_and_diff_use_only_the_first_parent`；列表包含双方历史，文件和 Diff 仅取第一父。前端元数据与详情卡分别验证合并标记。 |
| 游离 HEAD 与空仓库 | `red-empty` → `green-scope`／`green-edges`；游离 HEAD 从当前对象开始，unborn 为空且视图显示「还没有提交」。 |
| 读取失败显示原因 | 宿主对坏 HEAD、坏 SHA、非法游标、旧 Workspace ID、替换目录返回原因；前端失败清空、迟到成功与迟到失败不能覆盖当前选择，均见 `green-edges`／`green-frontend`。 |

附加边界：`red-scope` → `green-scope` 核对 Workspace 子路径、嵌套仓库排除及恶意 hook／filter／fsmonitor／credential helper／外部 diff 哨兵不执行，读取前后 index 字节相同。`history_preserves_binary_and_symlink_kinds_and_cross_boundary_renames` 验证二进制、文件→symlink、gitlink 排除、跨范围重命名及未改动路径拒绝。`red-time` → `green-time` 防止异常 Git 时间破坏整页。

## 检查与度量

产品源码指纹见 [product-source-sha256.json](product-source-sha256.json)。正常完整 hook 与提交身份见 [VALIDATION.json](VALIDATION.json)，原件逐份哈希见 [RAW-MANIFEST.json](RAW-MANIFEST.json)。

- `coverage-rust`：31 个 Git 读取模块用例全部通过，零忽略；协议生成器检查通过。LCOV 在 `coverage-rust-final/lcov.info`。后续类型元数据修正只把 UTC 秒的 TypeScript 声明改为项目既有 `number` 映射，不改变 Rust 读取函数；对应协议与 TypeScript 检查另行保存。
- `green-frontend-current`：45 个历史与既有改动／Diff／审阅／Git 视图用例全部通过；V8 LCOV 保存在 `target/coverage/typescript/lcov.info`，已另存持久 `coverage-originals/`，见[原件清单](coverage-originals-manifest.json)。
- 实际 crapper 最终结果：[41 个变更函数](changed-functions-final.json)全部 CRAP <10，最高 7.0；包含未做原生 UI 覆盖的薄 React／Tauri 接线。[输入与适用性](metrics-final-provenance.json)绑定源码原字节，原始 `crapper-final.txt` 保留在证据根。
- 实际 dryer 最终结果仅有 `main.rs` 的 `toolchain_status`／`model_settings` 为 1.00，两者与起点原字节相同；本票没有引入 ≥0.8 的重复。
- 实际 mutator 的 33 个当前工具候选全部有有效 KILLED；另有 10 个语义候选全部 KILLED，共 43 个唯一当前候选，无剩余存活。[逐项原始回执审计](mutation-audit-final.json)、[当前工具点对照](mutation-current-sites.json)、[汇总](mutation-summary-final.json)均已绑定候选原字节。重命名选项曾有一次真实 SURVIVED，补充 `diff.renames=false` 真实夹具后同一候选被杀死；原件保留。[历史无效索引](invalid-history.json)的 17 条记录原样保留；merger 核对当前有 16 条仍无 receipt，另 1 条 run `1794638456517670000-34785` 是过早历史分类，后续已有独立有效 K 且已在上述 43 项内，其旧 wrapper-failure 指针不存在。历史分类不代替最终回执，详见 [MERGER](MERGER.md)。

正常 `.githooks/pre-commit` 完整 `pnpm check` PASS：协议、格式、文档、TypeScript、Clippy、全部测试成立；Rust 1194 passed／0 failed／26 既有 ignored，desktop 488、Gateway 48、scripts 145。13 个变更产品文件的提交前指纹、检查后磁盘字节与已提交 Git 对象逐一相等。

保留失败：`green-empty` 为 Tauri Host 类型拼写错误导致 COMPILE_ERROR，修正后后续宿主检查通过；它不计作有效 RED。首次 TypeScript 检查与协议生成并行产生缺导出错误，之后显式发现时间字段映射与测试数组取值的类型缺口，后一次类型失败原件为 `typecheck-before-fix.txt`；最早那次并行检查只保留会话命令输出，不作为门槛证据。前端测试的类型收紧不放宽任何行为断言，旧测试原字节已保留。

没有运行原生 UI、真实 Provider／模型、默认应用数据、Keychain、TCC、推送、main 合并或 GitHub 写入。本票为 P2 Git 的历史切片，durio 标记与 Run／ToolCall 跳转属于票 100；不宣称 P2 Git 整行通过。

行动与理由见 [ACTIONS.md](ACTIONS.md)。

## 合并与下游

已同步 95 的 Box／operation／conflicts 协议；94 的历史专用请求与夹具不引用这三个形状，自动组合后未新增手工产品适配。`git_read` 保留 conflicts 与 history 模块，协议生成函数同时导出两票类型。93 的 ReviewPanel 接线需保留 `GitHistoryPanel`；100 以 `git_history`／`GitCommitSummary.sha` 和既有 ToolCall Git 效果连接历史标记与跳转，仍等待 96。场景 13 尚未整场通过。
