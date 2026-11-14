# 88：Git 识别与文件树状态

实现分支：`ticket/88-git-identification-and-tree-status`。起点：`101da0f850f949f5bc1675b004601ffe99eb067e`（`02d829fcc949dd50e8da2da94be84eb95ce50741` 的后代）。仅本地工作；产品提交 `4595b66b93e54835ec5aacd5ef6de9cd05eab59f`；功能、自动切片、度量与提交 hook 完整检查已通过。票 88 已并入 INT 并技术关闭（待用户接受），见 [merger 记录](MERGER.md)。

## 接口与范围

- `apps/desktop/src-tauri/src/git_read.rs` 是项目仓库读取入口；内部的 `nested`、`status` 保持为私有模块。只使用固定 `git2 =0.21.0`、`libgit2-sys 0.18.8+1.9.7`，vendored 静态构建，关闭默认传输特性。版本和校验和记录在 Cargo.lock。
- 协议定义位于 `crates/protocol/src/git.rs`，经现有生成器输出 TypeScript。成功、非仓库、失败互斥；失败不携带上次成功快照。
- 文件状态相对 Workspace；忽略的未跟踪文件和嵌套仓库内部不返回。重命名使用目标路径，复制由 libgit2 的 index 对 HEAD 比较判定。
- 前端 `gitTreeView.ts` 产生头部、字母、嵌套／冲突标记和删除行，合并连续刷新并拒绝迟到结果；`FilesPanel.tsx` 按视图呈现。
- 外部 gitdir／commonDir 随当前 Workspace 绑定；初始化与 Git 指针变化后增减监听，并要求绑定完成后重新读取。Git 元数据损坏不会丢掉原有的 Workspace 文件监听。
- 后续票可复用 `test_support::git::GitFixture`（`root/area/git/git_at/command_at/write/commit/workbench`）。文件树的单一字母是展示投影；后续分组、部分暂存与 Diff 应继续扩展读取模块，不能由这个投影推回 index／工作区的完整关系。
- 不包含分组改动面板、Diff、历史、写操作、真实 Provider 或原生 UI 验收。本票的通过不代表 P2 Git 行整体通过。

## 自动证据

原始记录根：`/Users/nineofour/Durio-artifacts/p2-git-86/88/`（下表路径均从这里算起）。检查记录目录含原始 stdout/stderr、计划、开始／结束时间、Git 身份与输入哈希；覆盖率与度量另保留工具的原始输出。

| 行为 | 实现前 RED | 当前检查 |
| --- | --- | --- |
| 普通仓库、分支、不改 index | red-identification | 宿主通过 |
| 上级仓库、linked worktree、detached/unborn、非仓库 | red-relations-2 | 宿主通过 |
| M/A/U/D/R、子路径过滤、嵌套仓库 | red-tree-status | 宿主通过 |
| 仓库程序不执行（场景 2 的状态切片） | red-tree-status | 哨兵不存在、index 字节相同 |
| 读取失败清空（场景 3） | red-tree-status、red-refresh-failure、red-host-rejection | 宿主与视图通过 |
| 复制 C、合并冲突独立状态 | red-copies；冲突沿树状态切片追加真实 merge 回归 | 宿主通过 |
| 头部、字母、删除行、根目录动作 | red-header、red-header-facts、red-marks、red-deleted-rows、red-open-root | 视图通过 |
| 刷新合并与迟到结果 | red-refresh-burst、red-refresh-late | 视图通过 |
| 当前 Workspace 身份及目录替换 | red-workspace-routing | 宿主通过，旧 ID／替换目录拒绝 |
| 外部 Git 元数据监听 | red-metadata-paths | 真实 FSEvents 通过，上级仓库与 linked worktree 均覆盖 |
| 未初始化 submodule | red-submodules | gitlink 保留嵌套标记，子模块失败不覆盖主仓库结果 |
| 慢读取期间的合并刷新 | red-inflight-refresh | 同一 Workspace 保持一次在途读取及一次合并后续读取 |

## 验收逐项映射

| 票 88 条目 | 自动证据与实现落点 |
| --- | --- |
| 1 选定的只读库、宿主读取不调用 git | `git2-features.txt` 仅 vendored-libgit2；`git2-static-build.txt` 为 static=git2。产品 Git 读取均在 git_read 模块，系统 git 只出现在真实仓库测试夹具中。 |
| 2 五种 Git 关系 | `git_read::tests` 的普通、上级、linked、nested、non-repository 用例；含 unborn、detached、初始化与未初始化 submodule。 |
| 3 上级根提示与快捷打开、子路径范围 | `identifies_a_repository_above_the_selected_directory`、`reports_workspace_scoped_changes_and_does_not_execute_repository_programs`；视图头部与根动作、宿主 root_to_open 门控；接入既有打开文件夹流程。 |
| 4 字母、当前分支、嵌套与非 Git 标记 | 真实 staged／unstaged rename、copy＋普通 addition、merge conflict；纯视图验证 M/A/U/D/R/C、合并冲突、嵌套标记、短 SHA、非 Git 与删除说明行。 |
| 5 不运行 hook/filter/fsmonitor | 状态读取哨兵未创建，读取前后 index 原字节相同；credential helper 亦配置哨兵。仅证明场景 2 的状态切片，Diff 留给票 90。 |
| 6 失败不显示旧状态 | 损坏 index/config 的宿主返回原因；前端失败、拒绝、迟到结果与切走 Workspace 的用例；旧字母与删除行清空。对应场景 3。 |
| 7 自动／手动刷新、合并且不阻塞界面 | 真实文件与外部元数据事件、初始化重绑及旧监听移除；视图连续触发与慢读取合并；Tauri 命令通过既有 off_main 阻塞线程池读取。 |
| 8 共享真实仓库夹具 | 临时仓库与独立应用数据、清除全部继承 GIT_*、独立全局配置和合成身份，未使用默认应用数据或真实凭证。 |

无效尝试保留：`red-relations/` 是命令参数错误，工具判为 COMPILE_ERROR，不计作有效 RED。详细过程见 [行动记录](ACTIONS.md)。

## 度量与交回

- `green-rust-final/receipt.json`：27 个宿主／真实 FSEvents 用例 PASS，协议生成器 `--check` PASS；最终 LCOV 为 `coverage-rust-final/lcov.info`。
- `green-frontend-final/receipt.json`：13 个视图用例 PASS；V8 LCOV 同时生成。视图源码与测试自第五轮变异后未变，协议仅调整说明注释。
- [Rust 变异清单](mutator-rust-final.json)：45 个当前候选有效 K（识别 9、嵌套 10、状态 14、监听 12），零当前存活／无效。已删除的复制补充 `.renames(true)` 为 retired，不混入 45 点。
- [TypeScript 变异清单](mutator-ts-final.json)：31 个当前候选有效 K，零当前存活／无效。两种语言共 76 个。每项都有原始 receipt 与同一失败目标的诊断比较，不能只看 mutator 标签。Rust 清单还核对最终源文件字节与原始 receipt 哈希。
- [变更函数 CRAP](crap-changed-functions.json)：56 个产品函数，最大 8.006（`mark_copies`），前端最大 7.0。原始全文件 `crapper-final.txt` 包括未修改入口函数的更高值；它们不计入本票变更结论。
- `dryer-final.txt` 的唯一 ≥0.8 候选是 `main.rs` 的 `toolchain_status`／`model_settings`，score 1.00；两者与起点逐字相同，见 `dryer-scope.json`。本票变更函数没有 ≥0.8 重复；没有扩大范围改写工具链或模型接口。
- 原始文件哈希见 [归档清单](artifacts-sha256.json)，最终产品字节见 [源码清单](product-source-sha256.json)。原始记录全部留在持久目录，worktree 中的 `.metrics`、LCOV 已另存。

薄呈现组件与 Tauri 封装没有原生 UI 覆盖；业务行为按已约定的宿主接口和纯视图接缝验证。产品提交 `4595b66b93e54835ec5aacd5ef6de9cd05eab59f` 的 mandatory pre-commit hook 完整 `pnpm check` PASS，详见 [检查记录](full-check.json) 与原始 `commit.log`：desktop 444、Gateway 48、scripts 145；Rust 共 1149 passed／0 failed／26 ignored，忽略项保持原有声明。协议、格式、文档、TypeScript 与 Clippy 同时通过。merger 已完成合入后的 35/35＋13/13 检查及组合完整 hook，见 [整合记录](MERGER.md)。

历史限制：`red-relations` 为错误命令参数；覆盖率首轮命令选项错误、第二轮最后导出缺目录均保留，当前最终轮已完整 PASS。TS 前三轮中的超时／无 receipt 及入口未执行记录不计有效 K；第四轮存活、Rust 首轮存活及其修正过程均保留在原始归档与行动记录。

## 自主裁定

- 游离 HEAD 在视图显示 SHA 前 8 位；协议保留完整 SHA。
- 文件树中的删除条目保留为只读说明行，避免凭不存在的路径提供文件操作。
- Git 的忽略语义适用于未跟踪文件；已经跟踪的文件仍如实显示其改动。
- 状态读取和元数据监听留在后台；75 ms 仅是内部合并窗口，不作为大仓库耗时承诺。同一挂载的 Workspace 不并发开启多次扫描，切换 Workspace 的旧结果不能发布到新视图。
- libgit2 不执行外部程序的能力以真实仓库哨兵测试验证；实现依据为 [git2 0.21.0 清单](https://docs.rs/crate/git2/0.21.0/source/Cargo.toml) 和本机下载的固定版本源码。
