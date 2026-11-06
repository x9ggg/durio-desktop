# 与固定集成候选同步前的保护

当前分支 `codex/p1-72-user-release`，HEAD `fcf0edca41ed2eb68110fc48cdb3251eed3a45ac`，真实索引为空。对照候选为 `85defb3ad6492353170bc7bbddfbba4379a80fb9`。本轮没有切换、重放、暂存、提交或移动分支。

`sync-prep-1/manifest.json` 固定全部本票源码与新交付（含 ignored raw/profile/coverage）的字节数和 SHA。`tracked.patch` 保存所有已跟踪改动；`untracked-and-all-delivery.tar.gz` 保存新增源码和完整新交付目录，不包含它自身。备份动作没有修改真实索引或 refs。执行脚本 `scripts/prepare-sync.py`；已有备份不覆盖。

## 重叠与迁移

当前与 85def 的产品重叠共 11 文件：`host.rs`、`review/tests.rs`、`run_manager.rs`、`run_manager/tests/recovery.rs`、`store.rs`、`store/recovery/tests.rs`、`store/runs.rs`、`runView.ts` 与测试、协议 `app.rs`、生成的 `index.ts`。完整路径见 manifest。

双方前 34 条迁移原文一致。85def 的第 35 条是已固定的服务身份／价格迁移，必须原文原位保留；本票临时 M35 的 SQL SHA 为 `8961d73852996b3c68c2778bf081c8fb7ead6762849cf03ceb38719d50154e30`，同步后整体追加为 M36。旧库夹具必须撤掉本票 4 个视图与表，配合最新定向 downgrade helper 形成真实旧 schema，不能只改 user_version。

## 最小可恢复步骤（尚未执行）

1. 同步前再核对 HEAD、空索引与 manifest；本票源码若有后续变更，另建新快照。等协调者固定含 59 修复和 68 核对的最新 int，不对暂时经过的旧候选运行 full。
2. 在保留当前树与备份的前提下，由协调者选择独立副本重放，或在本树使用 Git 的工作树三方切换把未提交内容带到固定 int。后者必须保留备份，先保持 detached，逐文件解决冲突；不用 stash、reset 或覆盖式恢复。若任一步状态不符，停止并从快照在新副本恢复，不对现有内容做猜测修复。
3. 冲突合并保留已固定价格字段、71 指标修复、59／64 生命周期实现与本票独立用户确认事实。M36 只追加；协议从 Rust 重新生成，保留 control 11。新接口只在 app/UI，不能把用户确认混为 OS Collected。
4. 核对快照中的本票 raw、首次失败和旧交付原字节。分支只在确认 fcf 为目标祖先、没有本票提交被丢弃后快进到固定 int；之后在该基线上完成本票代码提交与正常 hook。
5. 对迁移顺序、恢复/确认、审阅/恢复、实际 lease 和零 signal 执行已准备的受影响验证；复用仍适用的 TS 检查与精确 RED/GREEN。实际原生构建使用重新绑定新候选的独立双 guard overlay，既有 native72a-source-1 只作准备记录，不能冒充同步后的构建。

当前有效精确 GREEN：readiness-green-1、idempotence-green-1、recovery-registration-green-1；当前大覆盖 `rust-coverage-receipt-1` 为 INCOMPLETE（其两处失败已由精确 RED/GREEN 定位修复），未运行 zero-signal spy 或原生构建。同步准备不改变这些证据的适用范围。
