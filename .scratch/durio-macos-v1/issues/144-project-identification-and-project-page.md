# 144：共享 TS/JS 项目识别引擎与 ProjectPage

ID: 144
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-11-30 用户接受）
Assignee: none
Blocked by: 142
Parent: 141
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-11-30 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Updated: 2026-11-30（用户接受并快进合入 main）

父规格：[141：多项目与多 Workspace 底座](141-multi-project-and-multi-workspace.md)。沿用其已确认范围、领域契约、测试接缝与授权边界；编号为本地编号。

**What to build:** 建立共享的 TS/JS 项目识别引擎 `identification.rs`（与 `turn_context.rs`、`verification/plan.rs` 共用清单与包管理器判定），提供 `identify_project` 宿主命令与清单变更自动刷新，并交付项目页 `ProjectPage.tsx`（项目名编辑、带来源标注的识别摘要、验证命令入口与监听状态，预留工作目录与危险区分节）。

**Blocked by:** [142](142-project-workspace-schema-and-multi-project-host.md)（Core Store Schema 与多项目宿主 API）。

## Acceptance criteria

- [x] 新建 `apps/desktop/src-tauri/src/identification.rs`，将 `package.json` 读取与 `LOCKFILES`/`manager()` 判定抽离为单一来源，供 `identification.rs`、`turn_context.rs` 与 `verification/plan.rs` 共用；自动测试断言三者对同一样本得出完全一致的包管理器结论。
- [x] `identify_project(project_id)` 对项目内活动 Workspace 执行只读识别（绝不执行任何项目脚本，也永不写入 Project Memory）：
  - **TS／JS 生态**：识别 `package.json`（项目名、`scripts`、`dependencies`/`devDependencies` 映射已知框架清单）、锁文件／`packageManager` → 包管理器、`tsconfig.json`／`jsconfig.json`、`package.json#engines`／`.nvmrc`、Git 远端（经 `git2` 只读配置，不运行 `git` 进程）、按扩展名统计的语言占比（复用 `project_files::walker`，遵守忽略规则并排除 `.git` 与 `node_modules`，预算上限 **≤ 20,000 文件、≤ 5 秒**，超限时诚实标注「已截断扫描」）；
  - **非 TS／JS 生态**：仅报告语言占比与 Git 远端，框架与包管理器明确显示「未识别」，绝不猜测；
  - 每项识别结果带 `{ value, sourceFile, identifiedAt }`，清单文件损坏（如非法 JSON）时如实报告失败原因。
- [x] 清单文件经 `FileWatch` 变更后自动触发重新识别并更新项目页结果。
- [x] 交付 `ProjectPage.tsx` 与纯视图模块 `projectIdentificationView.ts`：包含项目名编辑、项目识别摘要（显式注明「识别出的包管理器将作为 Agent 安装依赖的默认选择」）、验证命令分节入口（复用既有 Verification 面板）、监听状态（`监听中 / 正在重新同步 / 不可用原因`），以及供[票 149](149-workspace-removal-and-project-erasure.md) 接入的「工作目录」与「危险区」分节容器。

## Scope and verification

对应父规格第 1.4 节（Track A3）。主要变更范围：`apps/desktop/src-tauri/src/identification.rs`（新）、`turn_context.rs`（复用共享包管理器判定）、`verification/plan.rs`（复用共享包管理器判定）、`main.rs`、`crates/protocol/src/app.rs`、`apps/desktop/src/ProjectPage.tsx`（新）、`projectIdentificationView.ts`（新）。

本票与 Wave 2 兄弟票 [143](143-project-sidebar-quickopen-archive-and-tab-isolation.md)、[145](145-multi-workspace-host-and-provider-private-dirs.md) 在前端和宿主文件上尽量解耦；多 Workspace 添加／重新定位／移除与危险区清除的界面接线归[票 149](149-workspace-removal-and-project-erasure.md)。文件数与时间预算边界测试采用可注入上限参数，不在测试里构造 20,000 个真实文件或实等 5 秒。

验证沿用[父规格的 Testing Decisions](141-multi-project-and-multi-workspace.md#testing-decisions)：接缝 ①（TS/JS 样本、纯 Rust/Python 样本、损坏 `package.json`、超预算目录与清单更新用例）与 ③（`projectIdentificationView.test.ts`）。本票通过只证明 Track A3 切片。

## Comments

- 2026-11-30：从[父规格 141](141-multi-project-and-multi-workspace.md)拆出，`Status: ready-for-agent`，`State: open`，尚未批准实施。
- 2026-11-30，实现与核验（分支 `ticket/144-project-identification` @ `f9249ee57`，合并 `7ef9957ed` ＋ Wave-2 集成接线 `6475b6c46`，Wave 2，已集成于 `int/p2-multi-workspace-141`，待用户接受）：新建 `identification.rs` 并与 `turn_context.rs`、`verification/plan.rs` 共用包管理器解析（三方一致单测），实现只读 `identify_project`（TS/JS 识别、非 TS/JS 诚实「未识别」、`git2` 远端、20k/5s 可注入预算与截断标注、不写 Project Memory），并交付 `ProjectPage.tsx` 与 `projectIdentificationView.ts`（`6475b6c46` 将 `ProjectPage` 接入主工作台）。双路独立核验通过：`verifier-rust`（#80，核验 Rust／Protocol 侧 `c4314feea`，clippy 0 警告、targeted Rust 21/21 通过，后续 `f9249ee57` 仅改 TS 故结转通过）与 `verifier-ts`（#82，复核 `f9249ee57` 修复 #79 两项，Biome `lint:ts` 235 文件 0/0、desktop TS 696/696 与 `build` 通过）。保持 `State: open（已实现于 int/p2-multi-workspace-141，待用户接受）`；未推送、未写 GitHub。
- 2026-11-30，用户接受并本地合入 `main`：`int/p2-multi-workspace-141` 完成双轴 `code-review` 修复（`934e28684`、`d1aa8a4ee`，含 `ProjectPage` 监听状态单一来源收敛），独立复审获准（`review-spec` 0 findings #166、`review-standards` 0 hard violations #172），完整 `pnpm check` exit 0（986 JS／TS ＋ 1,508 Rust）。按用户授权（「没问题就合入」），`main` 从 `da6290dab` 快进至 `d1aa8a4ee`；本地状态置为 `closed`／`completed`；未推送、未写 GitHub。
