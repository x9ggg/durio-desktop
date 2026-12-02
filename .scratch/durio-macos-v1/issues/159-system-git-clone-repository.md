# 159：系统 `git clone` 克隆仓库

ID: 159
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-02 用户接受）
Assignee: none
Blocked by: 157
Parent: 154
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-02 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 4e0fe0e10
Updated: 2026-12-02（用户接受并快进合入 main）

父规格：[154：工作台 P2 收尾](154-workbench-p2-closing.md)（Track E1 · Wave 3；**唯一 Wave 3 Schema 迁移：v57 → v58**；仅因串行化核心库唯一 `MIGRATIONS` 序列与项目彻底清除表清点依赖 [157](157-global-replace-checkpoint-and-undo.md)）。依据：[票 22 Answer](22-project-workbench.md#answer)、[票 19 Answer](19-storage.md#answer)（Q10）、[票 25 Answer](25-isolation-route.md#answer)（宿主 Git 再执行）与 [CODING_STANDARDS.md](../../../CODING_STANDARDS.md)。

## What to build

让用户在欢迎屏、侧栏项目区、项目页（以及票 160 的 `>` 命令面板）经「克隆仓库…」对话框输入 HTTPS／SSH（及本机 `file://`）仓库地址与目标父目录，由宿主以当前用户身份直调已发现的系统 `git` 执行仓库克隆（保留用户系统凭证助手与 `SSH_AUTH_SOCK`、不依赖 Node 工具链、绝不采集密码），全程具备两段式耐久意图记录、完整参数／协议／SSH／检出安全护栏、流式脱敏进度、可取消并等进程组确认收束后安全清理独占暂存目录，克隆成功发布后直接打开为新项目或加入当前项目（若登记失败则保留磁盘仓库并支持仅重试登记）。

## Blocked by

- [157：全局替换、手动代码检查点与撤销替换](157-global-replace-checkpoint-and-undo.md)（串行化 Schema 迁移 v56 → v57 → v58 与核心库表清点）

## Scope & Implementation Contracts

- **两段式耐久记录（Schema v57 → v58，票 19 Q10 & ADR 0001）**：
  - 新增 `clone_operation` 表（`STRICT`，含 `id`、脱敏源 URL、目标父目录路径与目录对象身份、目标文件夹名、独占暂存目录路径与身份、最终目标路径、落位模式 `newProject`／`addToProject`、目标 `project_id`、状态 `pending`／`cloning`／`published`／`registered`／`cancelled`／`failed`／`unknown`、起止时间与结局明细）。
  - 克隆派生子进程前先提交意图记录，阶段推进与结束后更新结果；应用崩溃重启时核对未收束记录标为 `unknown` 并如实披露暂存目录是否存在（不自动盲删）；应用退出时监督终止在途克隆进程组并等待收束。登记到核心库项目彻底清除表清点清单（清除关联项目时仅清理或解除引用，绝不删除磁盘目录）。
- **系统 `git` 发现与执行边界（票 22 & 票 25）**：
  - 直接复用 `Toolchain::git_program()` 定位 Command Line Tools `usr/bin/git`（不要求 Node 或包管理器已登记），以宿主当前用户身份执行，保留用户 `HOME`、系统凭证助手与 `SSH_AUTH_SOCK`，绝不弹窗采集或落盘任何密码／私钥。
  - 固定参数顺序为 **`git -c ... clone --progress --no-recurse-submodules -- <url> <staging_dir>`**（全部临时 `-c` 必须位于 `clone` 之前，确保绝不持久化写入目标仓库 `.git/config`）。
  - 在已校验的非项目 `cwd` 运行，显式收窄：`-c core.hooksPath=/dev/null`、`-c core.fsmonitor=false`、`-c init.templateDir=`、`-c protocol.allow=never`、`-c protocol.https.allow=always`、`-c protocol.http.allow=always`、`-c protocol.ssh.allow=always`、`-c protocol.file.allow=always`、`-c protocol.ext.allow=never`、`-c http.followRedirects=initial`、以及清空检出期过滤配置（`-c filter.lfs.process=`、`-c filter.lfs.smudge=`、`-c filter.lfs.clean=`）；设置 `GIT_TERMINAL_PROMPT=0`、`GIT_ASKPASS=/usr/bin/false`、`SSH_ASKPASS=/usr/bin/false`，SSH 启用 `BatchMode=yes` 防未知主机／口令挂起，并设整体超时与流式 stderr 跨块脱敏。
- **URL、目标目录名与 `ProtectedDirs` 边界**：
  - 拒绝以 `-` 开头、含空白／控制字符或裸本地文件系统路径；拒绝 HTTP／HTTPS URL 内嵌 `user:pass@` 或 `token@`（防止秘密落入 `origin`、日志或进度）；允许 `https://`、`http://`、`ssh://`（不含内嵌口令）、SCP `git@<host>:<path>`（不含内嵌口令）与 `file://`（单独核对空／`localhost` host、URL 解码真实路径且拒绝 `ProtectedDirs` 禁区）。
  - 目标文件夹名校验为单一安全路径分量（拒绝 `/`、`..`、`.`、空字符串与控制字符）；目标父目录与最终路径均通过 `ProtectedDirs` 校验（拒主目录、根卷、系统目录、应用数据区与钥匙串）；最终目标目录须尚不存在或为已核对 `DirectoryIdentity` 的空目录（非空目录拒绝）。
- **独占暂存目录发布、取消收束清理与登记解耦**：
  - 在已校验的父目录内创建 durio 独占唯一暂存目录（`.durio-clone-<uuid>.partial`，记录 `DirectoryIdentity`）作为 `git clone` 目标。
  - 仅在进程退出码 0 且**整个进程组确认收束**后原子无覆盖发布至最终目录（若原为预存在空目录，临发布前复核其 `DirectoryIdentity` 且仍为空后再落位；若变为非空或被外部替换则拒绝覆盖并保留用户目录）。
  - 取消或失败时：向独立进程组发 `SIGTERM`（宽限后 `SIGKILL`），**等待整个进程组确认收束**并核对暂存目录身份仍归本次操作后，才仅删除该暂存目录；若暂存目录被外部替换、出现外来内容或无法确认收束，则保留目录并如实列明原因。
  - 克隆成功发布后调用既有 `Workbench::open`（打开为新项目，默认）或 `Workbench::add_workspace`（加入当前未归档项目）；若登记失败（例如所选项目在克隆期间被归档），**绝不删除已克隆完成的仓库**，而是保留在磁盘并如实报错、允许仅重试登记。
- **前端「克隆仓库…」对话框**：
  - 入口挂载在欢迎屏、侧栏项目区与项目页「工作目录」分节（供票 160 从 `>` 命令面板复调）；支持输入 URL、选择父目录、自动推导并可编辑文件夹名、选择落位方式、查看流式进度、点击取消及登记失败后一键重试打开／加入。

## Acceptance Criteria

- [x] 非空 v57 核心库升级到 v58 后旧数据完好、`PRAGMA foreign_key_check` 零异常，且旧库逆向升级链与核心库表清点断言通过；崩溃重启可识别未收束 `clone_operation` 并标为 `unknown`。
- [x] 在仅登记 CLT `git`、未登记 Node 工具链的环境下，能克隆本机 `file://` 裸仓并无缝接入打开为新项目或加入当前项目。
- [x] 全部安全护栏可复验证：
  - 受控 `init.templateDir` 注入无害标记 hook 作阳性对照（不加护栏会触发、经本命令执行零触发）；
  - 回读克隆出仓库的 `.git/config`，证明所有临时 `-c` 选项未持久化写入；
  - 含子模块的源仓库克隆时不自动递归检出子模块；
  - `-` 开头参数注入、HTTP／HTTPS 内嵌口令／token、裸本地路径、非允许协议、`file://` 指向禁区、非法目标文件夹名、`ProtectedDirs` 父／目标路径与已存在非空目标目录均被拒绝；
  - 流式进度 stderr 在跨 chunk 边界上仍能正确脱敏已知秘密。
- [x] 独占暂存发布与取消清理所有权成立：取消克隆（含取消与成功交错）会等进程组收束并仅清理本次独占暂存目录；预存在空目录正常落位且变为非空时拒绝覆盖并保留原目录；暂存目录被外部替换时拒绝盲删并如实报告；克隆发布成功但登记失败（如目标项目已归档）时磁盘仓库完好保留，且仅重试登记即可成功。
- [x] 完整 `pnpm check` exit 0，含接缝 ① 与接缝 ③ 新增自动化测试。

## Comments

- 2026-12-01：从[父规格 154](154-workbench-p2-closing.md)（经 Codex 只读评审修订）拆出（Track E1 · Wave 3，Blocked by `157`，推进唯一 Wave 3 Schema 迁移 v57 → v58），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。未修改产品代码、未推送、未写 GitHub。
- 2026-12-02，实现与核验（分支 `ticket/159-system-git-clone` @ `5e2b3973d` [主实现 `254ef598f` ＋ 修复 `5e2b3973d`]，Wave 3，合并提交 `a5efd6e03`，Schema v57 → v58，待用户接受）：完成 `clone_operation` 两段式耐久表（含项目彻底清除清单登记、退出监督等待与重启 `reconcile_unfinished` 标 `unknown`）、`Toolchain::git_program()` 直调系统 `git -c ... clone --progress --no-recurse-submodules --`（临时 `-c` 不持久化至 `.git/config`、受控模板 hook 阳性对照零触发、URL／`file://` symlink+`..`+`.git`+`gitdir:`/`commondir` 指针全路径 `ProtectedDirs` 校验、流式 stderr 跨块脱敏）、独占暂存目录无覆盖发布与进程组收束安全清理、并发 `retry_registration` 串行化与登记失败磁盘仓库保留；前端交付 `<CloneDialog />` 与单调状态机 `cloneView.ts`（接入欢迎屏、侧栏、项目页与票 160 `>` 命令）。双路独立核验通过（`verifier-ts` #109、`verifier-rust` #110；`clone::tests` 14/14、`cloneView.test.ts` 9/9），并在 `8bdf40c9d` 补齐 Seam C 跨票回归测试（`seam_c_unified_155_157_159_backup_erasure_ledger_and_restore_reconcile`），通过双轴 `code-review` 终审（`review-154-std` #141、`review-154-spec` #142）与完整 `pnpm check` exit 0（**2,674 通过**／0 失败／26 ignored／0 警告）。保持 `State: open（已实现于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，cmux 原生界面验收与缺陷修复（`fix/154-native-findings` @ `eaf5cacc3`，待用户接受）：Round 1（`91768d302`）中 S3.1 正常 `file://` 克隆与 `.git/config` 护栏通过，S3.2 中途取消克隆虽成功打断，但宿主读进程组成员遇 macOS 瞬态 `Operation not permitted (os error 1)` 无法确认收束，保留 1 个 `.durio-clone-*.partial` 暂存目录（`cancelled`／`staging_retained=1`）。随后在 `eaf5cacc3` 修复 `crates/platform/src/group.rs`（`cooperated()` 在 `grace_ends` 内重试瞬态 `PermissionDenied`，保持超时 fail-closed、无 `SIGKILL` 升级，+4 单测）与 `apps/desktop/src-tauri/src/clone.rs`（提取 `confirm_owned_group_after_exit` 轮询只读 `confirm_owned_group`，仍要求 `child.wait()` 与 `process_group_alive == Ok(false)`，+单测及真实多进程 `file://` 取消回归测试），获独立双轴复审 `review-native-fix`（#151）0 findings 与全量 `pnpm check` 2,680 通过；Round 2（`eaf5cacc3`）R2-S3.2 定向复验通过，取消终态「已取消／用户已取消克隆」、零 `EPERM` 或保留告警，磁盘 0 个 `.durio-clone-*.partial` 且无 `clone-slow`，核心库为 `cancelled`／`staging_retained=0`，详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)。保持 `State: open（已实现并通过 cmux 原生验收于 int/p2-workbench-closing-154，待用户接受）`；未推送、未写 GitHub。
- 2026-12-02，用户接受并本地合入 `main`：用户显式确认按选项 1 接受规格 `154`（子票 `155`–`160`），最终产品提交 `eaf5cacc3` 通过完整 `pnpm check` exit 0（**2,680 通过** [desktop TS 846、Gateway TS 65、fixtures 155、Rust workspace 1,614]／0 失败／26 ignored／0 警告）、双轴 `code-review` 与原生修复复审均 0 findings，两轮 cmux 原生界面验收组合 S0–S4 **13/13 场景通过**（含 R2-S3.2 取消克隆进程组收束与零暂存目录残留复验通过，详见[原生界面验收报告](../deliveries/154-workbench-p2-closing/native-20261202/README.md)）。`main` 从 `9c8a8d0b4` 以 `git merge --ff-only` 快进至 `int/p2-workbench-closing-154`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
