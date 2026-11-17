# 99：标记已解决、继续与中止

ID: 99
Type: task
Status: ready-for-agent
State: open
Assignee: none
Blocked by: 89, 95, 96
Parent: 86
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（仅发布本地实施票；远端恢复后创建真实映射）
Updated: 2026-11-14

父规格：[86：P2 Git](86-p2-git-operations.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 合并冲突处理完后，用户在 durio 内把文件标记为已解决并继续完成这次操作；也可以中止，回到操作开始前。

**Blocked by:** [89](89-editor-conflict-blocks.md)、[95](95-merge-conflict-detection.md)、[96](96-commit.md)。

## Acceptance criteria

- [ ] 「标记为已解决」暂存该文件，对被删除的文件同样适用；文件仍含冲突标记时先警告，由用户确认后才执行（P2 场景 11）。
- [ ] 文件仍待审阅时可以标记，只提示不阻塞。
- [ ] merge 进行中且冲突已全部解决时，CommitBox 预填 git 准备好的合并信息，提交即完成合并。
- [ ] rebase、cherry-pick、revert 提供「继续」：以非交互方式执行并接受 git 准备好的信息；继续后出现新的合并冲突时如实回到冲突呈现。
- [ ] 仍有未解决的合并冲突时「继续」不可用并说明原因。
- [ ] 「中止」需确认，确认框写明工作区与 index 将回到操作开始前、期间的解决结果会丢失；确认后仓库回到开始前的状态（P2 场景 11）。
- [ ] 该 Workspace 有未收束的写入 Run 时「中止」不可用并说明原因；执行期间持有写入归属（P2 场景 8 的中止部分）。中止前不自动建检查点。
- [ ] 继续与中止都留下两段式记录；造成的文件变化按既有的外部修改规则进入编辑器与审阅。

## Scope and verification

不从面板发起 merge、rebase、cherry-pick、revert。

验证沿用[父规格的 Testing Decisions](86-p2-git-operations.md#testing-decisions)：接缝 ①③；场景 8、11。领域依据：[票 41](41-git-operations-surface.md#answer) Q6。 本票通过只证明本切片，不自动宣告 P2「Git 操作面」行通过。

## Comments

- 2026-11-18 自主裁定（实现者 A1，依据：票 41 Q6 → 86 §3／§8 → 93/95/97 既有做法 → 最小可逆）：
  - A1 一处判定：继续与中止此刻能否执行由宿主 `GitPanel::in_progress` 与派发前检查共用同一组纯函数（`continuation`／`subcommand`）给出原因，界面只呈现（新增只读命令 `git_in_progress` → `GitInProgress`），与 97 BranchPicker `unavailable` 的做法一致。继续按整个 Repository 的未合并条目门控（95 边界：子目录 Workspace 过滤后的空列表不代表已全部解决）；merge 的「继续」不可用并说明「在 CommitBox 提交即完成」。
  - A2 合并信息预填：取 git 写下的 MERGE_MSG，按 git 经编辑器提交时的默认清理去掉 `#` 注释行（`# Conflicts:` 等），只在 merge 进行中提供；用户改动后不再回填。CommitBox 提交仍原样（`--cleanup=verbatim`，票 96）。
  - A3 合并的解决结果与 HEAD 相同（例如全部采用当前侧）时 index 对 HEAD 无差异；合并进行中不再以「没有已暂存的改动」拒绝，提交即完成合并。范围外已暂存／冲突的预检（票 96 A1）不变。
  - A4 残留标记警告：标记暂存的是磁盘版本，所以经既有 `open_file` 只读取磁盘文本，用票 89 的 `conflictView` 识别；文件已删除或不是文本时不警告，直接暂存（删除也随之暂存）。警告后须明确确认，取消不执行。仍待审阅时只在冲突行给提示，不阻塞、不改变审阅状态。
  - A5 中止与切换共用写入归属门控（同一 `ownership`），原因按动作写「暂不能中止」／「暂不能切换分支」；执行期间持有归属直到结果记下。继续不取归属（86 §3 只列切换与中止），但继续与中止结束后都按磁盘核对打开的缓冲（外部修改规则）；未保存门控只在切换前触发（86 §3），中止不另加门控。中止前不建检查点。
  - A6 继续、中止的 git 子命令不接受 `--` 之后的参数（本机 git 2.54 实测 usage 129），这两条命令不追加 `--`；`--continue` 在面板既有的非交互环境（`GIT_EDITOR=/usr/bin/true`）下接受 git 准备好的信息。
  - A7 合入 INT 时票 100 的操作记录名称对三种新动作无分支：补「标记为已解决 <路径>」「继续进行中的 Git 操作」「中止进行中的 Git 操作」，并把名称 switch 改为按 kind 的类型化表（新增动作时类型检查强制补名称）。继续产生的提交是否在提交历史上带 durio 标记属票 100 的范围，未改动。
- 已披露限制：子目录 Workspace（仓库根在上级）时，面板命令在 Seatbelt 边界内无法读取上级仓库（git `unable to get current working directory: Operation not permitted`），与 93／96 的既有边界相同，需改为打开仓库根执行标记、继续与中止；继续的全仓库门控在子目录 Workspace 中照样生效（派发前拒绝）。未做原生界面验收。
