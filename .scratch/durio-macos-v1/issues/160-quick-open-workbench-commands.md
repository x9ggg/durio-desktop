# 160：QuickOpen `>` 工作台命令模式与 `⌘⇧P`

ID: 160
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-02 用户接受）
Assignee: none
Blocked by: 155, 157, 159
Parent: 154
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 4e0fe0e10
Updated: 2026-12-02（用户接受并快进合入 main）

父规格：[154：工作台 P2 收尾](154-workbench-p2-closing.md)（Track D3 · Wave 4 收口；**不改动核心库 Schema**，纯前端模式不新增无谓宿主协议，直接挂接 [155](155-global-instructions-and-instruction-management.md)、[157](157-global-replace-checkpoint-and-undo.md) 与 [159](159-system-git-clone-repository.md) 交付的真实界面入口）。依据：[票 22 Answer](22-project-workbench.md#answer)（Q16）、[GLOSSARY.md](../../../GLOSSARY.md) 与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

扩展快速打开（Quick Open）支持 `>` 工作台命令模式与 `⌘⇧P` 快捷键直达，修复现有 `⌘P` 快捷键判断吞掉 `⇧⌘P` 的问题，并建立零占位、穷尽映射的声明式工作台命令注册表——用户可纯键盘通过中英文模糊匹配一步触发工作台视图切换、顶层面板、项目与工作目录操作、全局搜索／替换、编辑器操作与当前工作目录的 Git 操作，不可用命令按当前上下文诚实置灰并标明原因，取消或关闭后焦点回到触发处。

## Blocked by

- [155：全局指令、按文件说明开关与说明文件管理页](155-global-instructions-and-instruction-management.md)（挂载真实全局「指令」面板回调）
- [157：全局替换、手动代码检查点与撤销替换](157-global-replace-checkpoint-and-undo.md)（挂载真实「全局替换」聚焦回调）
- [159：系统 `git clone` 克隆仓库](159-system-git-clone-repository.md)（挂载真实「克隆仓库…」对话框回调）

## Scope & Implementation Contracts

- **快捷键分发修复与模式切换**：
  - 修复 `isQuickOpenKey` 使其严格区分 `⌘P`（`metaKey && !shiftKey` → 文件模式）与 `⌘⇧P`（`metaKey && shiftKey` → 预填 `>` 进入命令模式），由文件面板与主工作台共用同一快捷键分发，绝不重复触发或串扰。
  - 扩展纯前端 `QuickOpenMode` 为 `'file' | 'project' | 'command'`（前缀 `#` 项目模式、前缀 `>` 命令模式、默认文件模式），不新增无必要的宿主协议命令；支持在面板内随时增删前缀无缝切换模式。
- **零占位穷尽命令清单（直连既有真实回调与确认界面）**：
  - **视图与面板**：
    - 切换到工作台 / 切换到项目页 / 切换到历史搜索
    - 聚焦文件树 / 聚焦全局搜索 / 聚焦全局替换（将文件面板子页与输入框聚焦提升为工作台可调度接缝）
    - 打开或切换模型服务面板 / 工具链面板 / 数据管理面板 / 全局指令面板
    - 切换到快速打开文件（`⌘P`） / 切换到项目切换（`#`）
  - **项目与工作目录**：
    - 打开文件夹… / 克隆仓库… / 添加工作目录… / 查看已归档项目与会话
  - **编辑器与当前工作目录 Git**：
    - 保存当前文件 / 关闭当前标签 / 切换当前文件行尾（LF／CRLF）
    - 刷新当前工作目录 Git 状态 / 初始化 Git（仅非 Git 时可用） / 聚焦提交框（CommitBox，仅 Git 时可用） / 打开分支切换器（BranchPicker，仅 Git 时可用）
- **可用性、模糊搜索与焦点管理**：
  - 每条命令携带上下文可用性谓词与不可用原因（如「当前没有打开的文件」「当前工作目录不是 Git 仓库」「当前没有活动项目」）；不可用项诚实置灰且回车不触发，不放任何无实现的空壳命令。
  - 支持中英文标题与关键词模糊匹配、上下方向键导航（自动跳过或明确标示不可用项）、回车执行、`Esc` 关闭后焦点准确回到打开前的触发元素。

## Acceptance Criteria

- [x] `⌘P` 仅打开文件快速打开，`⌘⇧P` 仅打开预填 `>` 的工作台命令模式，两者互不串扰；在输入框键入或删去 `>`／`#` 前缀可在文件、项目、命令三种模式间无损切换。
- [x] 穷尽命令清单中的每一条命令均绑定真实工作台回调（视图切换、文件树／全局搜索／全局替换聚焦、模型服务／工具链／数据管理／全局指令顶层面板、打开文件夹／克隆仓库／添加工作目录／归档视图、保存／关标签／切行尾、刷新 Git／初始化 Git／聚焦 CommitBox／打开 BranchPicker），无任何占位或空操作命令。
- [x] 中英文模糊筛选、上下键导航、回车执行、上下文不可用置灰（如无打开文件时禁用保存／关标签／切行尾，非 Git 目录时禁用 CommitBox／BranchPicker 并启用初始化 Git，Git 目录时禁用初始化 Git）以及 `Esc` 关闭回焦均有纯视图与交互测试覆盖。
- [x] 完整 `pnpm check` exit 0，含接缝 ③ 全部新增自动化测试。

## Comments

- 2026-12-01：从[父规格 154](154-workbench-p2-closing.md)（经 Codex 只读评审修订）拆出（Track D3 · Wave 4 收口，Blocked by `155, 157, 159`，无 Schema 变更），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-02，实现与核验（分支 `ticket/160-quick-open-workbench-commands` @ `20b71ea25`，Wave 4，合并提交 `750cbe166`，双轴评审收口 `8bdf40c9d`，纯前端无 Schema／Protocol 变更，待用户接受）：修复 `isQuickOpenKey` 并以单一捕获阶段分发器 `quickOpenShortcut`/`dispatchQuickOpenShortcut` 严格区分 `⌘P`（文件）与 `⌘⇧P`（`>` 命令），扩展 `QuickOpenMode = 'file' | 'project' | 'command'` 无损切换；落地 `workbenchCommandView.ts` 全部 23 条穷尽零占位命令注册表及静态完备回调映射（完整挂接视图切换、文件树／搜索／替换聚焦、4 个顶层面板、打开文件夹／克隆仓库／添加工作目录／已归档、编辑器保存／关标签／LF-CRLF 与 Git 刷新／初始化／CommitBox／BranchPicker），实现上下文可用性诚实置灰、中英文多词模糊匹配、跳过禁用项的方向键导航与 `createQuickOpenFocusTracker` 取消回焦。独立核验通过（`verifier-ts` #121，`searchView.test.ts` + `workbenchCommandView.test.ts` 33/33），随后在 `8bdf40c9d` 统一经 `files.showQuick(...)` 路由全部 QuickOpen 触发路径，获双轴 `code-review` 终审批准（`review-154-std` #141、`review-154-spec` #142），完整 `pnpm check` exit 0（**2,674 通过**／0 失败／26 ignored／0 警告）。保持 `State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，用户接受并本地合入 `main`：用户显式确认按选项 1 接受规格 `154`（子票 `155`–`160`），最终产品提交 `eaf5cacc3` 通过完整 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）、双轴 `code-review` 与原生修复复审均 0 findings，两轮 cmux 原生界面验收组合 S0–S4 **13/13 场景通过**（详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
