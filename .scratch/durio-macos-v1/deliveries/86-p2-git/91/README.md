# 91：批次与检查点捕获 Git 位置，恢复前提示 HEAD 差异

实现分支：`ticket/91-batch-capture-head-and-restore-precheck`。起点：`f0696e74d83292097e12280f1af4e87cb527c7a9`。产品提交：`932d5ff5b1be2d97990bf59ae9b25be612334aa4`，正常 pre-commit 完整检查通过。已正常快进并入 `int/p2-git-86`，完整来源 `9c1e579425a9176e0fe990fb399b4d6e0686c335`，技术关闭（待用户接受）；只验证 P2 场景 9 的恢复部分，见 [merger 记录](MERGER.md)。

## 行为与接口

- `git_read::capture_head` 使用票 88 的仓库发现与固定 git2 读取库，只读 HEAD，从同一个解析后的 Reference 得到分支和提交，不扫描 index、不启动项目程序。
- 每次基线／结果捕获在扫描开始时记录 `GitCapture { branch, head }`。unborn 分支没有提交，detached HEAD 没有分支；非 Git 与读取失败为空，不能因此阻止文件基线建立。
- 核心库以前向迁移增加 `code_checkpoint.git_capture`。批次透过既有唯一 `baseline_id` 关联捕获位置，不重复存储两份事实；结果检查点记录其自身捕获位置。旧记录不回填当前仓库状态。
- `Restore::precheck(batch_id)` 经薄 Tauri 命令 `restore_precheck` 返回未记录、位置相同、位置不同（两边位置与 `headChanged` 判定）或读取失败。根目录被替换时不读取替代目录。实际 `Restore::restore` 保留原有文件版本检查、写入门控与 index 保留规则。
- 恢复点击先读预检：位置不同或读取失败时呈现说明，用户可取消或继续恢复。连续请求、取消、切换 Workspace 或卸载使旧预检失效。HEAD 差异本身不作为恢复拒绝；真正文件冲突仍默认整批暂缓。

## 自动验收

原始记录根：`/Users/nineofour/Durio-artifacts/p2-git-86/91/`。每次 evidence 目录保留 plan、Git 身份、输入哈希、原始 stdout／stderr 和 receipt。

| 票 91 条目 | 自动证据 |
| --- | --- |
| Git 批次／检查点保留捕获时分支与 HEAD；非 Git 为空 | `a_batch_keeps_its_captured_git_position_after_a_branch_switch`、`unborn_detached_and_result_checkpoints_keep_their_actual_capture_positions`、`unavailable_or_non_git_capture_does_not_block_a_batch_or_invent_a_position`；含基线、结果、unborn、detached。 |
| 前向迁移，旧记录保持空且能读取／恢复 | `upgrading_old_checkpoints_keeps_their_contents_and_restores_without_inventing_git`：真实旧 schema 夹具撤去新列并恢复旧 user_version，由 `CoreStore::open` 生成迁移前快照与升级；旧批次审阅／文件版本不变，实际恢复成功。 |
| HEAD 不同时预检显示两边分支／短 SHA | `another_head_is_disclosed_before_restore_without_refusing_unchanged_files` 经宿主接口；`restore precheck names the captured and current Git positions before continuing` 经纯视图接口。 |
| 文件版本不符仍整批暂缓；HEAD 差异单独不拒绝 | `files_changed_on_another_head_still_hold_the_whole_restore` 与上项正常恢复用例；真实 index 原字节和 HEAD 保持。 |
| 切换分支后批次与检查点保留，内容不变 | 首项用例经系统 git 切换临时仓库分支，再回读原批次基线并恢复原文件。 |
| 捕获时 HEAD 读取失败不阻止批次，记录为空 | `unavailable_or_non_git_capture_does_not_block_a_batch_or_invent_a_position` 损坏临时 HEAD 后建立／收束批次并恢复。 |

附加失败路径：`precheck_reports_missing_or_unreadable_git_without_reusing_old_status` 覆盖损坏 HEAD、仓库移除、Workspace 根替换和未知批次。前端纯流程验证只在用户继续后执行一次，以及取消／迟到请求不能恢复旧批次。

## RED／GREEN 与度量

- 有效 RED：`red-capture`（缺少捕获位置）、`red-precheck`（没有两边 HEAD 信息）、`red-view`（缺少位置文案）、`red-unavailable`（缺少读取失败文案）、`red-flow`（缺少先提示／继续与旧请求隔离）、`red-branch-precheck`／`red-branch-view`（同提交不同分支未如实提示）、`red-late-error`（取消后迟到错误仍外泄）。
- 最终 `coverage-rust-final`：124 passed／0 failed／1 原有 ignored，覆盖恢复、审阅、基线、批次与 Git 读取，附 LCOV；协议生成器一致性检查也通过。较早各轮 GREEN 保留其对应输入与范围。
- 最终 `coverage-ts-complete`：7 个纯视图／流程用例通过，附 V8 LCOV；当前失败可见，已取消预检的迟到成功与失败都不能影响新 Workspace。
- [CRAP](crap-changed-functions.json)：22 个变更产品函数全部 <10，最高 8.0291；薄 UI／Tauri 包装无原生覆盖，其复杂度仍满足门槛。
- dryer 对相关文件及宿主／前端／协议源扫描；没有涉及本票变更函数的 ≥0.8 候选。原始全量输出保留既有重复，不把未修改函数算作本票变更。
- [变异审计](mutation-results.json)：17 个当前有效 K，其中 mutator 工具 10 个，补充 SQL／数据流点 7 个；零当前存活或无效。每项保留原始 receipt、同一失败目标的诊断 compare、候选字节及源码 SHA-256。capture／存储未变的五点复用原件；修改过的预检／视图重测。历史旧源码测量共 18 项，含两个等价存活点；它们的原表达已改为显式 null 分支和 Symbol 令牌。全部保留，不混入当前计数。
- 正常产品提交 hook 完整 `pnpm check` PASS：[检查记录](full-check.json)，Rust 汇总 1162 passed／0 failed／26 ignored（既有声明不变），desktop 462、Gateway 48、scripts 145；协议、格式、文档、类型与 Clippy 同时通过。第一轮完整 hook 因既有 Verification 夹具的无列名 INSERT 失败；只补显式列名，原断言未变，精确用例 GREEN 后正常重试通过。失败原件保留，详见 ACTIONS。
- 原始文件校验和见 [归档清单](artifacts-sha256.json)，最终源文件绑定见 [源码清单](product-source-sha256.json)。原件均在持久目录，未依赖待回收 worktree 的 ignored 文件。

## Merger 协调

- 实现起点为集成 `f0696e74d`；实现者未写 INT、共享 README／SYNC 或 GitHub。fresh merger 已完成同步与快进集成、两侧受影响检查并技术关闭；下列重叠文件指针继续交给后续 90／92 merger。
- 与票 90：两票都接入 ReviewPanel，90 抽出 DiffView 与增加会话范围；91 的 `performRestore`／`restorePrecheckFlow` 与 `RestoreGitPrecheckView` 要保留。新 BaselineView 夹具填写 `gitCapture: null`。
- 与票 92：两个 Git 私有子模块和协议类型不冲突。两个尾迁移合并时保留 `git_capture` 与 `git_effects`；`store.rs::revert_user_process_recovery_for_test` 必须保留两列 DROP。
- 新迁移测试按 91 迁移的索引构造之前的旧 schema。合并后迁移顺序与旧 schema 夹具需一致：若 92 在 91 之前，可保留其列；若在之后，旧 schema 夹具也要撤去该后续列再重放，以免重复 ADD。此处只涉及合成旧库夹具，不改产品只追加的迁移语义。

## 限制与自主裁定

- 仓库在外部可并发变化，捕获位置描述扫描开始时读到的事实，不声称文件和 Git 元数据是一个原子快照。恢复实际写入仍核对文件版本。
- Git 仓库被移除时，预检展示捕获位置与「不是 Git 仓库」；当前读取失败显示原因，仍可选择按文件版本预检恢复。只有分支名称变化而 SHA 未变时提示分支差异，并明确 HEAD 相同。
- 来源裁定：票 41 Answer Q4 要求 HEAD 不同时明示、文件版本不符才暂缓；票 86 用户故事 41 与票 91 What to build 要求「另一个分支或提交」可见。同提交分支提示落实后者，同时不冒称 HEAD 改变、不增加恢复拒绝条件，因此与上位决议不冲突；责任票 Comments 保留对应解释。
- 短 SHA 使用既有文件树的 8 位惯例；完整 SHA 保存在协议与核心库。
- 没有运行原生 UI、真实模型、真实 Provider 或远端 Git；未修改 P2 验收场景或父票正文。
- 第一轮变异封装因 symlink CLI 入口未真正运行而无 receipt，全部作无效并保留；定位与改正见 [行动记录](ACTIONS.md)。
