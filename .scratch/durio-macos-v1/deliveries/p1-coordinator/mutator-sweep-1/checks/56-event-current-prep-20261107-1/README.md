# 56：当前源实际执行准备

状态：`ACTUAL_BOUND_NOT_RUNTIME_AUTHORIZED`。固定源 `017b0a5b1eb6da79bf5c81d1f42c77198632d477`；本目录是独立分支 `codex/p1-56-event-measurement` 的纯准备档案。worker 位于本工作树 `target/mutation-workers/56-event-current`。没有运行 Cargo/rustc、fixture、baseline、mutant、restored 或 full；未读共享 target。runtime 与外置阶段授权均为 false。

旧 prep `/private/tmp/durio-p1-56-event-measurement-prep-20261107` 原件未改，前后全清单核对见 `old-prep-preserved.*.json`。当前固定 Git blob 重新生成 **331 before / 332 after** 源，六计划各 **339 inputs**。相对旧 pin 只有九份票 51 TS 文件变化（含两份新文件），见 `source-drift.json` / `product-old-to-current.diff`；既定 Rust fixture 和目标字节完全相同，fixture SHA 仍 `cde393ff889fe564689741d096858700643c7f184b2f0c8202406952ac7db970`。不沿用旧 329/330/337 清点作为当前事实。

`node-import-closure.json` 给出两个 exact FQN 的实际 Node 调用闭包：scripted Gateway 使用 Node `-e`，覆盖 development 默认 main.ts 参数；只导入 fs/net/readline/path builtin。FakeUpstream 使用 `serve.mjs → fake-model.mjs`，仅导入 http/https builtin，没有动态 import/require/eval。选定场景不调用 Pi SDK、npm、node_run_row 或其他测试。外层 evidence runner 也只用 Node builtin。因而 measurement runtime 仅 APFS clone 固定 Node **v26.13.0**，Pi/npm 文件复制 **0**；没有复制整套 node_modules。正常提交 hook 单独只读复用现有 Prettier，未安装或修改共享依赖。

实际短 TMP：`/private/tmp/d56e-vovjrud0`，0700，无 alias；uid/gid/device/inode 与 socket 路径长度在 `short-tmp-identity.json` / `socket-paths.json`。正常 Cargo/rustc/Python 已绑定实际路径、SHA、owner 与已安装工具链 manifest；Cargo/rustc 没有执行版本命令。沿用正常缓存与工具 HOME，不新建/复制 Cargo home。Node/Python 仅执行工具版本读取。`environment.json` 固定 Node PATH、正常 Rust bin、短 TMP、单 target、jobs2/incremental0/threads1、offline/locked；禁止 helper override、compiler flags/wrapper、coverage 和秘密变量注入。

六阶段入口都在 **`commands.json`**，有实际 argv/cwd；按 `environment.json` 启动固定 Node 的 `scripts/agent-checks/evidence.mjs run`，再执行所列 audit argv：

1. `live.baseline` → `live.m50` → `live.restored`
2. `completed.baseline` → `completed.m51` → `completed.restored`

每阶段必须由 root 单独给窗口。mutant/restored 只接纳同 FQN 的新 PASS baseline 与完整 resource/artifact audit。`mutants/m50.diff` / `m51.diff` 一次只施加一点，恢复后核对原 SHA；入口不自动施加变异、续跑下一阶段或给授权。compare argv 与两套比较文件已具体化，RESOURCE_VALID 不等于 K。

实际 immutable harness 在 worker `.measurement56/`，七份文件全部进入 plans inputs：command/audit/scope/source-manifest/runtime-manifest/harness-manifest/binding。harness manifest 排除自身和引用其 hash 的 binding，避免循环。阶段授权在独立 `target/measurement56-control/root-authorization.json`，不进入稳定 inputs；阶段前后原字节由 wrapper 保存到新 evidence 目录。档案 `requests/` 保留提交前快照；seal 在 ignored `target/measurement56-control/requests/` 生成六份含实际 worker HEAD/binding SHA 的**未授权**请求，`commands.json` 指向后者。Root 激活稳定 runtime 标志后须更新对应授权的 binding SHA，不使用提交前 null 字段冒充实际候选。

先完成正常准备提交，再执行本目录 `seal_after_commit.py`。它仅写 ignored worker/control 的实际 parent HEAD，不授权运行；结果存 worker `.measurement56/preparation-seal.json`。根协调者接手时核对 seal、源/运行时身份和正常版本来源；在第一 baseline 前显式设置稳定 runtime/TLS scope 标志，再以新 binding SHA 授予一个外置阶段。之后稳定 harness 在六阶段间保持不变。

空间与缓存遵守 root 新门槛：**每次外层 build 前可用空间 ≥4 GiB**。共享 target 仅记录路径，没有 stat/read/list/open。根协调者取得窗口后如需强制 fixture 进入实际 binary，仅失效对应当前 `durio-desktop` test-bin fingerprint 标记；保留 binary、dep-info 与依赖 fingerprint，不运行 Cargo clean。正常 supervisor_program 仍自行构建/复核，不能用 helper override；其源未变，默认不额外清缓存。详见 `cache-policy.json`。

复用已验证 observer ABI，未再执行；command 字节与旧 ABI 核对版本完全一致，`abi-inheritance.json` 留来源。它只证明 observer 自身 ABI，不证明 watchdog timeout/cleanup。静态核对只做必要当前源/计划/工具/harness 身份与 Python AST；旧 Rust syntax 在相同字节上仍适用，未重复解析/研究。

准备过程保留三次静态组装失败：首次状态检查把本档案自身未跟踪文件算入、sha 参数类型错误、resume 缺少 socket_paths 变量；均未启动 Rust 或 fixture，修正后保留已生成材料并完成，没有覆盖旧 prep。`prepare.py` / `resume_after_harness.py` 是一次性历史组装记录，不可重跑覆盖；`verify_preparation.py` 是只读复核入口。

实际 Rust 名称/类型/lifetime、业务结果、资源 proof、artifact 新鲜度、两点 K/S 仍待 root 的执行窗口。没有推送、合并、关票或修改 INT/原 sweep。

## 2026-11-07 实际执行补记

协调者在上述准备提交固定后完成两个 exact 场景共六次实际检查：两项有效 KILLED、各自恢复 PASS，原始输入与资源证明见 [执行结果](RESULT.md)。本文件前文描述准备阶段，不把当时的 false 授权状态改写为已运行；实际激活与各阶段授权原件保存在 execution-root-1。
