# 操作记录

## 2026-11-07：静态准备

- 读取 root 实施简报、项目 AGENTS、testing／issue-tracker／domain／research、GLOSSARY、Seatbelt ADR、55 和 47 的适用规格，以及 implement-spec／ub-mode／tdd。按简报复用固定版本第一方源码证明，未发起线上调研。
- 核对主工作树与 INT 状态；INT clean，HEAD 为 `49ef6d51`，产品 `7511556b` 是其祖先。未修改已有工作。
- 使用 `git worktree add --no-checkout` 从该 INT 建立独立分支；先设 cone sparse 范围再 checkout，排除历史 `.scratch` 和 target。
- 只读比较 61 的进程观察接口及 73 的生命周期 WIP。root 确认本 scope 可复用 61 捕获身份并只读等待正常清理，不额外依赖完整 73 Join。
- 只加入测试输入接缝、真实已排队连接测试和既有真实自检测试的合成主目录／正常清理；生产 `std::net::TcpListener::bind`、手工 bool 和立即 accept 尚未改动。61 观察接口尚未合入，所以未编译，未声称测试通过。
- 准备两项精确 FQN 计划模板、未应用的最小生产补丁与检查次序。`command -v` 仅确认本机 crapper／dryer／mutator 路径，没有运行工具。
- 首次创建交付空目录时误在 INT 下建立两个空目录，随后仅以 `rmdir` 移除这两个自建空目录；复核 INT `git status --short` 仍为空。实际交付文件全部写入自身工作树。
- `git diff --check` 与未应用生产补丁的 `git apply --check` 静态检查通过，源文件 SHA-256 记录在 `source-prep.sha256`；未运行 Cargo、Rustfmt、fixture、native、mutator、运行时或全量检查，未复制运行时／target，未提交。

下一步：向 root 报告此 checkpoint 并释放等待槽位；收到 61 已验证合入与 Rust 资源窗口后续做真实 BEFORE 基线。

## 2026-11-07：合入已验证 61 后的静态准备

- 收到 root 指定的新 INT `50ce3a7a82bf9bc20ee78633ac4b47346abaf9c8`／产品 `01b4ce0d593543a70d7c121e54b92dca05ebcc98`；只读回读 INT clean 与实际接口。55-a66／a79 测量独占 Rust，本子任务没有取得构建／测试窗口。
- 将全部自有 WIP 原字节和模式、原 HEAD 源文件、tracked／staged diff、稀疏模式及自身索引备份至 `/private/tmp/durio-probe55-wip-before-int-20261107-001/`；tar 每项原字节及 mode 核对通过，备份仅 11 个自有目录／文件项（tar 102400 bytes），另保存自身 5596262-byte 索引。没有 stash／reset／clean／amend。
- 从已备份的原 HEAD 字节暂时还原自身 tracked 文件，正常 `git merge --ff-only 50ce3a7a...`；以 `git merge-file` 三方恢复自身 WIP。仅 constructor 两个相邻 cfg(test) 初值产生文本冲突，保留已验证 `test_processes` 和自有 `test_queued_loopback`，未改 61 行为。自身索引无暂存差异，稀疏范围未扩展，既有 untracked 测试／交付文件完整保留。
- `git diff --check` 和未应用产品补丁的 `git apply --check` 再次通过；生产 manual bool 仍在，没有提前应用重构。
- 静态核对 build.rs／Tauri 配置与 Cargo target：真实自检用 desktop binary test target，没有 library target；不需要 frontend、Gateway、Pi 或 node_modules。新增最小 BEFORE 执行组和未执行的绑定守卫，证据节点仅需要固定 Node bin/node／LICENSE；当前没有复制或执行 Node，也没有触碰任何 foreign node_modules／target。
- 计划始终设 `PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN=error`，本阶段不跑 pnpm。后续 normal full 前再准备自身私有完整依赖并记录 metadata 前后状态，不把 INT 的既有自动准备当本分支证明。
- 本轮仍未运行 Cargo／Rustfmt／fixture／native／quality／full，未提交。下一步只申请内部 Rust／target 资源窗口下的构建、绑定和两项 BEFORE；完整 Join 仍不在本次证明范围。
- 静态候选 `source-static-50ce3a7a.json` 绑定 163 份源码／配置／证据守卫输入；仅用标准库静态解析 JSON、校验稀疏模式原字节，Cargo.lock 仍为 Tokio 1.54.1／Mio 1.2.4。只读现有 Node 二进制的 SHA 与项目固定锁一致；没有把它复制进本树、没有执行 Node／绑定守卫。`git diff --check`、未应用补丁检查和 untracked probe.rs 空白检查均通过。

## 2026-11-07：获准 BEFORE 窗口

- root 在 55-a66／a79 六阶段结束后授予唯一 Rust 窗口，只允许真实 Supervisor build、desktop no-run 和两项 BEFORE。初始 7.78 GiB free，精确 Rust／quality 进程观察与 target lsof 为空；未绑定 RUSTFLAGS／wrappers／DYLD／NODE_OPTIONS 等均为空，没有适用 Cargo config。未读凭证、真实 Keychain 或默认应用数据。
- `before-1/target-before` 先 APFS 保存 root pin 的 3dc 普通 binary、.d 和 4 个必要 fingerprint，逐项 SHA／mode 相同。只格式化自有 supervisor.rs／probe.rs，未产生字节变化；冻结 163 项输入和实际 Rust 1.99.1／Cargo 1.99.1／Rustfmt 1.10.0 元数据。
- 真实 Supervisor build 与 desktop test no-run 均正常成功、fresh=false，原始 JSON／stderr／process 记录保留；源码 163 项均未变。Cargo 为本工作树生成普通 unit 259892bbead69c5d，因此验证原 3dc 其他文件未变后，只恢复先前失效的旧 marker；六个原普通文件最终逐项一致。COV 18 文件 SHA 保留。
- 只将实际已构建的 Supervisor／desktop test APFS 复制为自有 regular 文件，保留 compiler-artifact 和含本工作树路径的 .d，生成 source／binary／SHA 绑定。私有 Node 仅 bin/node／LICENSE 两份，按固定锁前后校验；没有复制完整 runtime、node_modules、Gateway 或 Pi。
- 两个精确计划分别经私有固定 Node → 来源守卫 → 项目 runEvidence 执行，DURIO_TEST_SUPERVISOR 进入守卫前为空，仅设置为已绑定真实构建副本。queued-positive 与 seatbelt-negative 各实际 1 PASS／0 fail／0 ignored，进程均 exit 0／signal null／timedOut false；队列／原诊断、真实 Seatbelt Passed、1＋2 个已登记 PID/start 的 not-live／tmp-empty marker 均核对。零 INVALID，不作 RED／K。
- 逐项复核项目 receipt 的 plan／stdout／stderr SHA、同一源码前后哈希、实际 Node、源 HEAD／root、所有二进制哈希：163 冻结输入＋4 构建生成 schema 共 167 个实际检查输入保持不变。源码保留旧 manual bool，尚未 retired。
- 结束时剩余 7.19 GiB，精确 Rust 进程 0、target handles 0。已把 BEFORE-RESULT／binding／plans／receipts 和实际资源事实回传 root，释放／交接窗口；没有产品补丁、AFTER、quality、full、原生应用、提交或全量依赖准备。完整通道／日志 Join 不外推，仍是 73 的范围。

## 2026-11-07：获准最小构造与 AFTER 窗口

- root 独立核对 BEFORE 两 receipts／原始产物和来源后授予本窗口，批准的 root review SHA 为 `8549b57b912f9104ffa32ffccad8dd0417deb1c6a5ca32fa1b5332d229bc1466`。前置再次确认 7.19 GiB、Rust 0、target handles 0，BEFORE 源／binary、普通 3dc／COV 均完整。
- 只应用已准备的 product-construction.patch：Tokio bind.await 立即 into_std；逐原字节变换核对，163 项中仅 supervisor.rs 的批准构造链改变，probe 测试文件及既有测试字节不变，未引入产品 deadline／策略。
- 相同普通 Cargo argv／有效配置／环境正常重编 desktop，fresh=false、19.17s、exit 0、signal null、额外信号 0，仍为 normal259；没有为旧 3dc 改 flags。AFTER binary 自有 regular 副本 SHA `8593d2a42e1d28e38b2752e321914a6576f1cbdab35df4a6b0f491830cfcd106`。Supervisor 源码、依赖与已绑定 binary 未变，按批准复用原 `80831995...c55b` 副本。
- 两个原精确 FQN／参数在新绑定 desktop 上均实际 PASS：队列阳性 0.11s、真实 Seatbelt 阴性 0.12s；同 fd15 queue／connector Join／原诊断保持，新的 1＋2 个 owned PID/start 均在业务断言前 not live／tmp empty，两个 test process 皆 exit 0／signal null／timedOut false，零 INVALID，无额外清理／信号。
- 核对 167 项实际输入前后稳定、唯一产品差异、测试字节、BEFORE 源和两 binary、普通 3dc 六文件及 COV 18 文件原 SHA；完成时 6.74 GiB、Rust 0、target handles 0，已回传 root 可释放。旧 bool 已真正删除且行为保持成立，当前 retired，绝不记 K；历史未测／无效结论不变。
- 此后只静态读取已安装 crapper／dryer／mutator 0.1.0 的 CLI／实现以固定具体输入计划与源 SHA；复制 61 已验证的 9 行 host-only coverage wrapper 原字节供后续使用，未执行。计划包含真实 dryer0.8、probe205–242 的 mutator inventory、root 另授覆盖率窗口和真实 crapper scoped 9 行 gate；明确禁止默认 auto-install、未绑定变异二进制、symlink 证据入口、timeout 当 K。
- 未运行 quality／coverage／mutant worker／full／原生应用／提交；不外推完整通道／日志 Join。

## 2026-11-07：group1 静态质量授权与 cache 盘点

- root 通知 INT 已为 `3fc708e94a6f19516566f76c73602b1c5ac7b608`、产品仍 `01b4ce0d`。静态比较 own 基线到新 INT 的 apps／crates／scripts／docs／约定／依赖／hook 差异为空，只有档案；163 源码、4 份生成配置、BEFORE／AFTER binary、工具源码及 wrapper SHA 均无漂移，没有机械重跑或改 own HEAD。
- root 随后直接授权 group1，73 保留唯一 Rust 窗口。将准备模板实化为新计划，经固定私有 Node 的项目 evidence 入口执行真实 dryer0.8 与 mutator --scan；PNPM error／Python 不写 host bytecode。原始输出、plan、process、receipt 保存在 quality-static-1。
- 真实 dryer 在四份指定源码中无 ≥0.8 候选，原指标 `{:candidates []}` 另存；真实 scoped mutator scan 在 probe205–242 报告 0 位点，执行 mutant 0／K 0，旧 bool 仅 retired。两项目 command/check receipts 皆 exit0／signal null／timedOut false、输入稳定；首次输出保留，无 INVALID，没有业务测试数声明。
- 只读既有 SWEEP target 目录和 COV18 文件 metadata，确认可复用的 build cache 为 `.../durio-p1-mutator-sweep/Durio-desktop/target/mutator-target`；`target/coverage` 仅报告，不是构建 target。旧 COV host 工件逻辑大小 237.71 MiB；不复用其旧结果证明本次源码。
- 按现有 host 工件、link／profiles allowance 给出预计新增 0.5–1.0 GiB、建议预留 2 GiB（模型 0.724 GiB，非硬上限）；只读时 free6.65 GiB。没有复制整个 target、没有写共享 target，73 完成后仍需 root coverage 窗口下 fresh≥4 GiB／占用／配置／保护产物核对。
- 更新 PLAN／checkpoint／ready 指针；尚未 crapper、coverage 编译或 fixture、mutant worker、full、native、commit。相同 group1 边界的授权保持，不重复询问。
- root 已接受 group1 有限结论，并确认 coverage 复用既有 mutator-target、不复制 target；待 73 当前两组回交后再授窗口。PLAN 中已填具体 target 并保留 window pending，未启动 coverage。

## 2026-11-07：coverage 通过，私有依赖 ready

- root 在 73 回交后授权 coverage 窗口；fresh 6.50 GiB、Rust／target handles 为 0。APFS 保存受保护普通/COV 24 文件及 normal259 六文件，没有复制 target。只用批准的 host-only wrapper 编译 `durio_desktop --test`，生成实际 unit `8c7c3411a01716bb`，source/配置 165＋schema 4，保护产物未变。
- 同两个精确 FQN 均在绑定的 instrumented binary 自然 PASS，真实资源 marker 保留；只合并两份新 profraw，导出实际 LCOV，再运行真实 crapper。生产 probe CRAP 9.0128，8 helper 全部 <10，最高 9.4261；无产品／质量失败，见 `coverage-1/RESULT.json`。当前旧 bool retired／0 K 口径不变。
- 首选 INT 缺固定 Codex 文件，首预检原输出保留；改用 61 SHA 匹配的实际副本。root 在依赖准备阶段要求先回交 Rust，轻量核对 Rust0／handles0、free5.73 GiB，不清理，见 `coverage-1/RUST-RELEASE.json`。coverage Cargo flags 仅子进程局部，未写持久配置。
- 新鲜离线 install 和仅克隆已验证依赖后直接 install 的两次初始尝试，在私有空策略缓存缺 published metadata 时停止，原输出和 INVALID 保留，均是依赖准备失败。最终只读 APFS 复制真实既有 `lockfile-verified.jsonl` 到私有缓存，不改条目、未禁用策略；由 pnpm 正常判定锁文件通过并完成本树 offline/frozen/ignore-scripts install。
- 私有 Node v26.13.0、pnpm 12.16.1，8 个锁定资产、20,066 immutable files、607 自有链接，四 workspace 元数据绑定本树；error-mode readiness exit 0、元数据前后相同。`full-runtime-4/READY.json` 汇总，安装与 manifests／metadata 前后原始记录保留。没有 foreign node_modules 写入，依赖组未带 Cargo 配置。
- 正常 product hook 尚未启动；root 再授普通 Rust 窗口后使用 `full-hook-1` 普通子进程日志，届时只由正常 Git hook 跑全量一次。没有 FF／提交、native 或真实凭证；73 合流时按其已有 `wait_completion` 适配 `probe::finish` 的旧 accept Join，不抄 73 WIP。

## 2026-11-07 正常钩子与交付

- 合入 root 核对的 archive-only INT `3fc708e94a6f19516566f76c73602b1c5ac7b608`，167 项实际输入稳定。仅暂存两个 Rust 文件，树为 `9cca90fe843410ee424da664dfa6f031b442273c`。使用私有 Node v26.13.0／pnpm 12.16.1 和依赖校验 `error`，由正常 Git 钩子启动 `pnpm check`。
- 首轮执行到 Gateway 时，189 字节的私有 `TMPDIR` 使 Unix socket listen 返回 `EINVAL`。用同一精确现有 Gateway 用例仅变更 `TMPDIR`，复现长路径失败、短路径通过。两次诊断使用 `--test-force-exit`，只作成因证据。首轮三叶 worker 在 PID／PPID／UID／start／argv／cwd 与本轮 Git 祖先 fresh 匹配后各收到一次 `TERM`，原 Git 退出 1，首轮 raw 和状态原样保留。该轮暂存树和依赖元数据保持稳定。
- 重试守卫最初误读 readiness 枚举。保留该预检记录，把守卫预期改为实际 `PRIVATE_RUNTIME_READY`；三份元数据原已匹配，这一步没有启动钩子或改依赖。随后只将实际普通钩子的 `TMPDIR` 切为已证明的 26 字节私有路径，其余环境、argv、源、依赖和暂存树一致。
- 普通钩子自然退出 0、signal null、额外信号 0。Desktop 367、Gateway 48、脚本夹具 125 全通过；Rust 932 通过／0 失败／25 忽略，两项真实自检在全量均通过。产品提交 `a6f4986d0ef2a99fdceef753463e8956690bba13` 的树即原暂存树，167 份输入和三份依赖元数据仍匹配。原始 stdout、stderr 与进程记录见 `full-hook-2`。
- 正常 Cargo 刷新共享普通 3dc binary、.d 与三个 fingerprint。未恢复共享 target；事前 APFS 副本可还原 24 个精确预检哈希，旧 COV 未变，四个独立绑定工件均重新核对。03:14:22.793752Z 已交回 Rust 窗口，Rust／target／自有短临时目录句柄均为 0，剩余 5,907,812,352 bytes。此后只归档本票证据。
