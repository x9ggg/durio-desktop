# 61／55 测量与准备归档独立整合

2026-11-07，fresh merger 持有 INT 唯一写入 lease，从 `99edfcf906edec5732c31428c414ce54d534ae72` 依次合入两份已完成的归档；产品始终与 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989` 非 `.scratch` 字节相同。本次只核对归档与既有记录，不运行 Rust、fixture、full、native 或安装，不访问共享 target，不重启旧 worker。

| 来源 | 完整 incoming | 普通本地合并 | 合并后 tree | 实际 hook |
| --- | --- | --- | --- | --- |
| 61 `021a6d84a73faf7fd389efd2a96e1af88398c07d` | 指定 `61-remaining-prep-20261107/` 内 903 项 | `b5851c0e405931a19b7fe948ffbc7c3a34ff3247` | `48ce55e9ce43a721cedefea0fb507b13c8516f2b` | SKIP／exit 0 |
| 55 `8c7127242fe2e156d57121ab4db54416976d9667` | 指定 `55-remaining-prep-20261107/` 内 199 项 | `f54d1506b34346e6780bff76f04da29651c131f0` | `44e7eb5eba525104060419f58700abd4f7ccb05d` | SKIP／exit 0 |

两源候选起始 clean，均从完整 merge-base `7511556b` 核 incoming；61 的历史 preparation 亲支一并核对，没有只看末次提交。两个 source archive 子树分别为 `fba072088154015839d1318e7b629cf79349c239`／`aee3ece12a560a20468e6f2b11e9f02083d6eafa`；1102 份实体的 Git blob、SHA256、mode 均与来源提交相同。暂存 index 与合并后 tree 均核为旧树和来源归档的精确并集。

61 入口：[续做记录](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/CONTINUATION-20261107.md)、[F2 原始结论](../../deliveries/p1-coordinator/mutator-sweep-1/checks/61-remaining-prep-20261107/runtime-window-F2-20261107-2/README.md)。55 入口：[有限静态准备](../../deliveries/p1-coordinator/mutator-sweep-1/checks/55-remaining-prep-20261107/README.md)。root 已保存的 [61 重开副本](../../deliveries/61-pi-coding-tools/gate-record-failure-20261107/README.md)保持原字节。

## 独立证据核对

[独立 audit](audit/independent-source-audit.json)逐项核对 61 的 332／334 源码 manifest 和 55 的 292／293 源码 manifest：使用已归档前后快照与固定 Git pin blob 重建 SHA；不是在旧 worker 或 runtime 上再执行准备。Runtime 原始 manifest、前后核验声明与 receipt 绑定按其记录范围回读，没有重新 hash 当前运行时树。

61 F2 baseline-2 的 receipt 仍绑定实际执行 HEAD `229a53008f6554df0dfdcfb5ee80db7832a734e6`／产品 `7511556b`，归档／合并 HEAD 不能替换该身份。receipt 的 plan、stdout、stderr 三份原始 SHA，261 输入前后相等、唯一精确 FQN、TEST_FAILED／exit 101／无 signal／无 timeout，及 RESOURCE_VALID audit 与原始业务／资源输出均吻合。正常 Fx shutdown 和 Gateway／Supervisor／FakeUpstream 捕获的 PID＋start 结束证明先于 NotStarted 业务断言；normal_stop_requests／buffer_answers 为空，wrapper signals 0。

实际只注入本合成核心库 `buffer_decision` INSERT 故障，真实 Pi write 未派发：marker 未变、执行事件 0、上游请求 1；Run failed 且保留 `injected gate failure` gap，唯一 ToolCall 仍 Running／endedAt null／pid null／grant null。该结果是有效业务 RED，不能记变异 K／S。首 baseline-1 仍为 Cargo 前空间 guard 的 INCOMPLETE／INVALID，原件与 SHA 均保留。

实际失败二进制 gzip 的 SHA 为 `c3a3919e6de29b54dd14c2abe8fb0c1cc892d8f9f7b710d00c7fc9e50e46670b`；仅流式解压核对 SHA `8337ff6719bff9ac16254e8f245edf42e750581ce68c035c8038cf77cb7c02f1`／70,667,680 字节，并核对直接归档 `.d` SHA。原始 Cargo artifact 指向当前 worker 且 fresh=false，与归档元数据一致；没有读取共享 target 或旧 cache 原件。334 源／21,999 runtime 文件／597 链接的原始声明与 activation 输入哈希一致；本轮不重新认定现存 runtime 字节。F2 窗口 release 原件为 runtime_authorized=false。

61 其余 18 行为点＋2 编译控制仅静态扩展、未 seal／未编译／未运行；须在产品修复后另绑新 pin，不产生新的 K／S／compile INVALID。55 当前 bound-7511556b-3 仅含 a66／a79 两个有限 case、6 plans／2 compare；原 schema 及 task-state metadata 准备失败保留，私有 APFS Node／Pi 闭包的逐 SHA 原始声明与 manifest 已核。保存的 [55 closeout](audit/source55-closeout-FINAL.json)为 runtime_authorized=false／gate exit 125／零 Rust、fixture、baseline、mutant。55 hook SKIP 不代表产品测试 PASS。probe 仍未测，Tokio bind→into_std→原 accept 是待审建议。

## 状态与验证边界

本次未改责任票。57 closed、61 open／fresh fix61_gate_record_failure、73／74 partial/open、47／76 open 保持；父 47／76 原正文、既有 18 行、旧关闭／失败／RED／INVALID 原件保留。原 62 点台账仍为 32 个原位点有效 K；57 共享 helper 的 1 site／2 scopes K 单列；22 Fx 及 home/probe 1 仍未完成。README 测量口径和 SYNC 当前首段中遗漏的旧状态本次纠正，历史 dated 段落保留。

[preflight](audit/preflight.json)、[61 merge](audit/merge61-result.json)、[55 merge](audit/merge55-result.json)、[protected blobs](audit/protected-before.json)与 [原始输出索引](audit/RAW-INDEX.json)可复查。两次普通 `git merge --no-ff --no-commit` 后检查暂存范围，再普通 `git commit`，未包装为 check:evidence，未绕过 hook；文档命令与 hook 显式设置 `npm_config_verify_deps_before_run=error`，没有共享安装。归档-only hook 的 SKIP 和当前摘要文档检查分别记录。

外部完整原始 Git／hook stdout、stderr、exit、所有 before／after tree 原始列表继续保留于 `/tmp/durio-61-55-archives-merger-20261107-5fmpqs8i/`；此处保存可归档的必要原件和独立审计。只运行离线 Git／SHA／gzip／文档检查，不重复确定性产品测试。没有 push、main 合并、GitHub 写入、真实模型、Keychain、签名、TCC 或默认开发数据操作；未清理任何工作树或 target。


文档入口实况：普通 `pnpm --config.verifyDepsBeforeRun=error docs:format ...` 以 `ERR_PNPM_VERIFY_DEPS_BEFORE_RUN`／exit 1 拒绝，因为安装结构与工作区不同；没有运行安装。随后通过已存在的 pinned Node 直接调用仓库同一 `scripts/agent-checks/documents.mjs`，只对 README／SYNC 格式化并显式检查，均 PASS。三份原始 stdout／stderr／exit 保留在 `audit/raw/documents-*`；这不构成 pnpm 包装入口通过，也不替代产品检查。普通 Git hook 没有改写或绕过。

[合并后独立审计](audit/independent-integration-audit.json)确认原树 26,794 项中仅 README／SYNC 两份当前摘要变化，其余 26,792 项 mode／object 原字节保持；203 个显式保护项及两份源归档实体再次核对一致。暂存 `git diff --check` 仅报告原始 pnpm stderr 的 EOF 空行，原始字节保留；没有受维护文档空白错误。
