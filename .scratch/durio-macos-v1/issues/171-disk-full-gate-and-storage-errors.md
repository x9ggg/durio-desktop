# 171：磁盘满（ENOSPC／SQLITE_FULL）门禁、多卷 `statfs` 预检与停止／撤权保活

ID: 171
Type: task
Status: ready-for-agent
State: closed
Resolution: completed（2026-12-08 用户接受）
Assignee: none
Blocked by: none
Parent: 170
Stage: P2
GitHub: none
GitHub last known: not-created
Sync: pending（2026-12-08 用户接受、本地 closed／completed 并快进合入 main；远端恢复并获授权后创建真实映射并回读）
Implementation baseline: 983f7b1a5
Updated: 2026-12-08（用户接受并快进合入 main）

父规格：[170：执行生命周期全量闭环与跨模块接管（P2）](170-p2-execution-lifecycle-closing.md)（Wave 1，与 [172](172-pause-boundary-and-write-lease-handover.md) 共享最终派发／退出边界，推荐顺序集成 `171 → 172`；**无 Schema 迁移、无 Wire `PROTOCOL_VERSION` 变更**，仅增 Tauri `app.rs` DTO）。依据：[票 10 Answer](10-execution-lifecycle.md#answer)、[票 19 Answer](19-storage.md#answer)、[CODING_STANDARDS.md](../../../CODING_STANDARDS.md)、[GLOSSARY.md](../../../GLOSSARY.md) 与 [测试约定](../../../docs/agents/testing.md)。

## What to build

建立贯穿启动、核心库事务、Blob、Relay、批次结算与控制入口的结构化存储满保护门禁：① 严格区分 `DiskFull` 与 `Corruption`，彻底修复 `store/startup.rs` 异常退出重启后把满盘或普通读错误报成 `StoreStartup::Damaged` 的风险；② 在 `crates/platform` 提供多卷 `statfs` 轻量预检（覆盖应用数据区卷、Workspace 卷及 `full_backup.rs` 外部目标父目录卷），在宿主落地全局 `StorageFullGate` 与跨五页 `StorageFullBanner`；③ 修复满盘时用户停止／确认退出（`terminal.rs` `Unrecorded::Refuse`）与审批／规则／模型撤权（`run_manager.rs`）被写库失败拦住的缺陷，明确分离「本次进程已封派发／已尝试收束」「意图已耐久落盘」「收束已确认」三类结果；④ 清扫全部静默写库吞错点。

## Blocked by

None (can start immediately; Wave 1 与 `172` 先定派发／错误接口边界并按 `171 → 172` 顺序集成)

## Scope & Implementation Contracts

- **统一结构化存储错误分类器（单源判定）**：
  - 定义 `StorageErrorKind::{DiskFull, Corruption, IoOther}` 贯穿启动预检、SQLite 事务、Blob 库、Relay、批次结算与控制入口：
    - `SQLITE_FULL`（error code 13）与**具可验证空间不足原因（`io::ErrorKind::StorageFull` / `libc::ENOSPC`）**的 `SQLITE_IOERR_WRITE` 分类为 `DiskFull`（不把一般 `SQLITE_IOERR_WRITE` 盲目判成满盘）。
    - `SQLITE_CORRUPT`/`SQLITE_NOTADB` 与 `PRAGMA quick_check` 明确返回结构损坏行分类为 `Corruption`。
  - **修复异常重启误报损坏（P0-1）**：整改 `apps/desktop/src-tauri/src/store/startup.rs:145–194,226–237` 与 `host.rs:52–86`——只读打开、读取版本或 `check_integrity` 遭遇 `DiskFull` 或普通 I/O 错误时，绝不转为 `StoreStartup::Damaged` 或提供损坏移旁／新建空库入口，而是呈现明确的存储不可写／满盘启动阻止与重试提示。
- **多卷 `statfs` 轻量预检与作用点复查**：
  - 在 `crates/platform` 封装 macOS `statfs`（返回所在卷标识与可用字节，支持测试注入覆盖），在宿主单处定义默认低空间阈值常量（`STORAGE_LOW_FREE_BYTES = 256 * 1024 * 1024`）。
  - 预检按真实写入目标卷分别核验：应用数据区卷（开新 Run／新 ModelRequest 落盘）、目标 Workspace 卷（开新 `ChangeBatch` 基线写入）、用户选定的外部父目录卷（`full_backup.rs:154–177,229–238` VACUUM 与暂存写入）。
  - 进入作用点时复查门禁；即使穿过预检后在真实写入瞬间遭遇 `ENOSPC`，仍走统一 typed `DiskFull` 路径触发 `StorageFullGate`。
- **全局 `StorageFullGate` 与三类独立控制结果（P0-1）**：
  - `StorageFullState` 记录受影响卷列表、触发来源（`preflight | sqliteFull | enospc`）、`generation` 与触发时间，经 Tauri 事件同步至 `GlobalBanners.tsx`（`StorageFullBanner`，跨五页常驻、不挤压红绿灯）；「重新检测」须确认全部受影响卷故障条件已消失才解封，且**绝不自动重放此前被拒或失败的新动作**。
  - **阻断**：新 Run 受理、排队入队／出队启动、新 `ChangeBatch` 基线写入、新模型请求发送、新完整备份创建（绝不返回伪 `Accepted`）。
  - **放行且明确三类结果**（① 本次进程已封派发／已尝试收束、② 意图已耐久落盘、③ 收束已确认）：
    - **终端停止与确认退出**：整改 `apps/desktop/src-tauri/src/terminal.rs:693–708,1058–1083`，用户停止与 `request_quit_stop` 遇满盘写库失败时，改为记录未落盘缺口并**仍然下发停止信号收束进程**（不再因 `Unrecorded::Refuse` 直接返回拒绝而不发信号），返回明确结果告知「已尝试停止但请求未落盘」。
    - **审批／Workspace 规则／模型授权撤销**：整改 `apps/desktop/src-tauri/src/run_manager.rs:945–980,1478–1539`，当持久化撤权写库／写账本遭遇满盘失败时，**先即时封住内存派发与授权边界、尽力停止依赖该授权的在途 Run／工具／终端／作业**，同时写入不可绕过的本地撤权隔离状态供重启核对（确保 `#176` 重启时同样不放行已撤权活作业），并如实汇报「本次进程已封禁与停止，但撤权耐久落盘失败需释放空间后复核」。
    - **人工释放未决资源**：`run_manager/recovery.rs:54–81` 的 `confirm_process_release` 仍必须先可靠提交用户裁定再放行（满盘拒绝释放）。
- **全面清扫静默吞错与错误字符串化丢失类型**：
  - 整改以下全部位置，使满盘走 typed `DiskFull` 激活 `StorageFullGate` 并记录缺口／未决态，不再仅 `eprintln!`、吞最终记录或过早格式化为纯字符串：
    - `apps/desktop/src-tauri/src/terminal.rs:1371–1405`（`Terminals::write` 及收束落库）
    - `apps/desktop/src-tauri/src/run_manager.rs:472–475,3294–3296`（`Settle::record`、`record_process`）
    - `apps/desktop/src-tauri/src/run_manager/recovery.rs:191–193,235–245`
    - `apps/desktop/src-tauri/src/relay.rs:831–861,1024–1047`
    - `apps/desktop/src-tauri/src/review.rs:58–66`

## Acceptance Criteria

- [ ] 单元测试覆盖 `SQLITE_FULL`、带 `ENOSPC` 根因的 `SQLITE_IOERR_WRITE` 与 `SQLITE_CORRUPT`/`SQLITE_NOTADB` 分类互斥；**满盘后异常重启测试**证明 `store/startup.rs` 绝不把满盘或 `quick_check` I/O 错误误报为 `StoreStartup::Damaged` 或暴露新建空库入口。
- [ ] 多卷 `statfs` 预检测试分别覆盖应用数据区卷、Workspace 卷与外部备份目标卷，确认任一卷低空间时拒绝对应新动作并激活 `StorageFullGate`（含多卷列表与 `generation`），以及绕过预检后真实写入 `ENOSPC` 同样走 typed 路径；空间恢复后重新检测解封且不自动重放旧动作。
- [ ] 满盘控制保活真实入口测试证明：
  1. 写不下停止记录时，用户停止 Run／终端与确认退出仍成功发出停止信号并收束进程，如实回报未落盘缺口；
  2. 写不下撤权记录时，审批／规则／模型撤权仍立即封住内存授权与派发并停止在途依赖执行，重启隔离标记生效；
  3. 满盘期间 `confirm_process_release` 仍被拒绝（不绕过用户裁定落库）；
  4. 满盘发生在 `Accepted`／派发后或停机期间二次崩溃时，旧批次必要证据与未决阻塞状态完整保留。
- [ ] 上述全部静默吞错点均有失败回归测试验证不再吞错；`StorageFullBanner` 在五页均可见且具可读 `aria-label`；完整 `pnpm check` exit 0（含 `protocol:check`），既有 2,809 条测试零回退。

## Comments

- 2026-12-05：从[父规格 170](170-p2-execution-lifecycle-closing.md)拆出（Wave 1，无 Schema／无 Wire Protocol 变更），`Status: ready-for-agent`、`State: open`、`Sync: pending`，尚未批准实施。
- 2026-12-05：经 Codex 只读源码复审（P0-1 与重要硬化 #1）修订：补全 `store/startup.rs` 满盘防误报损坏、修复 `terminal.rs` 停止与 `run_manager.rs` 撤权遇满盘被拦、区分三类独立控制结果、扩展多卷（含外部备份卷）预检与全部静默吞错点清扫。未修改产品代码、未提交、未推送、未写 GitHub。
- 2026-12-05：Wave 1 实现分支 `feat/171-disk-full-gate`（`db1d7ddbd`）已 `--no-ff` 并入集成分支 `int/p2-execution-lifecycle-170`（产品合并提交 `aed025e2a`，`main` 保持在 `95674f638` 未改动）。主 checkout 真实 `.githooks/pre-commit`（`scripts/agent-checks/heavy.sh pnpm check`）全量通过（exit 0，0 失败，**2,830 通过／26 ignored**：`@durio/desktop` 974、`@durio/gateway` 65、`test:fixtures` 155、`durio-desktop` 1,498／22 ignored、`durio-platform` 95／4 ignored、`durio-protocol` 5、`durio-supervisor` 38；`SCHEMA_VERSION = 58`、`PROTOCOL_VERSION = 14`，`pnpm protocol:check` 通过）。实现与度量证据目录（3 组 RED→GREEN、3/3 变异 `KILLED`、CRAP 报告）：`/Users/nineofour/.gemini/antigravity-cli/brain/a4ee83dc-cfb0-4f6a-b74a-5bb11d6fb32d/scratch/evidence/171/`。保持 `State: open`，未改 `docs/acceptance/stages/p2.md`，未推送、未写 GitHub。
- 2026-12-08，用户接受并本地合入 `main`：用户显式确认接受规格 `170` 及子票 `171`–`177`（最终产品提交 `fbeb75f3b`，完整 `pnpm check` **2,979/0/27**，3 卷真实 `hdiutil` 磁盘满与双轴复审全绿，详见[交付报告](../deliveries/170-p2-execution-lifecycle/README.md)）。`main` 从 `95674f638` 快进至 `int/p2-execution-lifecycle-170`，本票本地置为 `closed`／`completed`；未推送、未写 GitHub。
