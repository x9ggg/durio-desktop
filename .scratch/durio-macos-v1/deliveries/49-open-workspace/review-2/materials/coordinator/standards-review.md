票 49 Standards 独立复审：存在 1 项独立复现的 P2 行为缺陷；另收到协调者补充的 P2 身份反例，独立性分别标注。候选 `edae5e186b1699a669bb1f708f6d778b87317b44..065b043b37c7e63af068e06289a5b0e5f1f55d1c`（代码 `ff1ca78e`），工作树干净。

- **P2，独立实证：保存前目录已不可读仍成功登记。** `apps/desktop/src-tauri/src/workspace.rs:245` 仅调用 `still_registered`，没有执行 `directory_state` 的 `emptiness/read_dir`；第 231 行使用此前状态。真实 `Workbench::open` 的 check 完成后、恢复写库前 chmod 000，确认 read_dir 已 EACCES；目录身份未变，结果仍为 Opened/Available，登记从 1 增至 2、当前项被切换，紧接 current() 为 PermissionDenied。违反票 49 AC2–3 的失败不切换及无访问权限拒绝约定；这是提交前已发生的失效，不要求跨文件系统/数据库原子事务。应在最终确认中重验可读性，使用该次空状态。证据 `permissions-probe-2.stdout`、`permissions-probe-2.stderr`；非零契约断言退出 101。
- **P2，协调补充证据：不同卷身份碰撞。** `crates/platform/src/macos.rs:108` 省略卷身份，仅 inode＋birthtime；协调者两份不同 VolumeUUID 的 exFAT 卷根均为 `(5,0)`，同挂载点换卷后 current 为 Available，重开 reused=true 并继承旧 Workspace/Project。该实验非本 reviewer 执行；证据见协调目录 `cross-volume/workbench-results.json`。需稳定卷标识或无法确认时拒绝，披露风险不等于接受。

文档标准：按 AGENTS、issue-tracker、domain、research、testing、ADR0001/0002 与 ub-mode 核对，未发现独立的硬性编码约定违规或值得提出的 smell。F2 已接回生产只读查询；F4 当前认领矛盾已更正。迁移 9 保留旧关系、rowid，未知身份不补造，安全上成立；重开旧记录必建新身份仍是 AC2 取舍，尚无用户接受，不将它判为已满足。

复用 check：101 个输入及三份原始产物哈希匹配，201 Rust＋109 Node 通过，2 Rust ignored 保留；未重跑全套。探针只在独有 /tmp 冻结副本、合成数据中运行；首次缺 trait import 的编译失败另存，不算 RED。无新增原生/TCC证据，未改仓库或操作磁盘镜像。

Standards：硬约定 0、独立行为缺陷 1（最高 P2）、协调补充行为缺陷 1（P2）、可选 smell 0。Spec 轴由协调者另行汇总。
