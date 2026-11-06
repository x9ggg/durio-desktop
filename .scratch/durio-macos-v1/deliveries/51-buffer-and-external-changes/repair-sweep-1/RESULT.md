# 票 51：修正口径后的缓冲保护补测

实施者为 Codex，分支 `codex/p1-fix-51-sweep`，独立树 `/Users/nineofour/.codex/worktrees/durio-p1-fix-51-sweep/Durio-desktop`，固定起点 `59bef0148fc3189129a661533e177ef9785439c9`。原始依据为冻结 `70c82114` 的 [50-51-manual.md](../../p1-coordinator/mutator-sweep-1/summary/resume-1/50-51-manual.md)。本轮只处理票 51，保留原交付与关闭记录，票保持 open，等待协调者整合复核。

未变异产品在新增行为用例上即通过，因此本轮修复覆盖缺口，并删去无人使用的删除返回值；不制造产品缺陷 RED。先保存 [65 项原产品基线](checks/manual-1/baseline/receipt.json)，以及清理返回值前的[删除失败行为基线](checks/refactor-baseline/receipt.json)，然后做最小清理。最终 [66 项基线](checks/manual-2/final/receipt.json) 全 PASS；每份变异比较均从未变异 PASS 开始，以同一命令、预期用例、环境和输入范围检查，仅声明实际修改的一个源文件，并核对属于失败用例的诊断。

## 原七处存活的处理

| 冻结位置与变异 | 处理结果 | 正常入口可观察行为 |
| --- | --- | --- |
| `buffers.rs:205`，`false → true` | [KILLED](checks/manual-2/final-mutant-recovery-mixed-eol.report.json) | 混合行尾磁盘文件形成规范化 LF／CRLF 草稿后，经 `Buffers::put_draft/recover` 恢复准确文本、BOM 编码、选定行尾与原磁盘依据，`mixed_eol` 为 false；磁盘不变。 |
| `editor.rs:289`，`false → true` | [KILLED](checks/manual-2/final-mutant-save-as-image.report.json) | `Editor::save_as` 创建的 GIF 签名内容，返回与普通打开相同的图片分类、准确字节与版本；不跳过图片分类。 |
| `file_watch.rs:50`，`&& → \|\|` | [KILLED](checks/manual-2/final-mutant-watch-identity.report.json) | 经 `Workbench::open` 重新登记同路径上被替换的目录，取得新 Workspace id；`FileWatch::follow` 重建监听、要求重新同步，真实 FSEvents 变化以新身份交给 UI。仅根路径变化也重建。 |
| `store/buffers.rs:75`，`> → >=` | [原 SURVIVED](checks/manual-1/mutant-unused-drop-ge.report.json)，冗余代码已删除 | 此布尔值无人使用；内部 `CoreStore::drop_draft` 改为 `Result<()>`，公开 Buffers／Tauri 原已为 `Result<()>`。DELETE、错误传播及幂等行为保留。 |
| 同行，`0 → 1` | [原 SURVIVED](checks/manual-1/mutant-unused-drop-one.report.json)，冗余代码已删除 | 同上。不存在的草稿重复删除仍成功；临时库拒绝删除时返回错误、草稿仍可恢复、磁盘不变。 |
| `store/buffers.rs:88`，`0 → 1` | [KILLED](checks/manual-2/final-mutant-draft-path.report.json) | 正常打开 Workspace 内 symlink 后保存草稿，恢复保留打开路径；链接改向后如实报告 Retargeted，保留未保存内容。 |
| `store/buffers.rs:89`，`1 → 0` | [KILLED](checks/manual-2/final-mutant-draft-target.report.json) | 同一入口保留原真实目标、Workspace 相对路径和依据版本，不把打开路径混作 target；两份磁盘文件不变。 |

删除返回值的两份 SURVIVED 原样保留，未把删除代码称作杀死变异。[调用者清单](checks/drop-return-callers.txt)与[最小产品差异](checks/product.diff.txt)列明清理范围。没有迁移；没有协议／跨进程接口变化。内部 Rust 方法的返回类型变化仅为上述 `CoreStore::drop_draft`，所有调用方原本都忽略布尔值。

## 工具发现与最终对照

实际 mutator 首轮 [6 KILLED／1 SURVIVED，exit 3](checks/tools/mutator-final.stdout.txt)。新存活是同一监听条件里第二个 `== → !=`（根路径）。原测试把多次 follow 的 Started 合并核对，重复监听多发的一次与后续根路径变化少发的一次会抵消。产品原逻辑正确；测试改为每步即时核对后，[该根路径变异](checks/manual-2/final-mutant-watch-root-ne.report.json)与[身份相等变异](checks/manual-2/final-mutant-watch-identity-ne.report.json)均由有效断言杀死；该行实际工具复跑 [3／3 KILLED，exit 0](checks/tools/mutator-watch-final-2.stdout.txt)。首轮输出与指标快照在 `checks/tools/auto-first/` 保留，后续快照在 `auto-final/`。

最终手工批次 [manual-2](checks/manual-2/) 的七处均为有效 KILLED：原五处可观察行为变异加监听的两个相等比较。未把编译失败、超时、零命中或外部工具标签作为证明。[restoration-and-comparisons.json](checks/restoration-and-comparisons.json)逐份列出 `killedBy`，并确认恢复后 145 个输入文件全部与最终通过基线一致。每次恢复原字节后 touch。首次 65 项基线与首次七个比较，以及结构调整后的第一份 66 项基线均保留，未覆写。

- [manual.py](scripts/manual.py) 保存精确计划、变异 diff、原始 stdout／stderr、源码哈希和 compare 回执；`DURIO_51_CHECK_SERIES=manual-2` 选择最终批次。所有目录拒绝覆盖旧证据。
- 使用本树 APFS clone 的热 `CARGO_TARGET_DIR=<本树>/target`，自动 worker 与手工对照共享；没有另建全树编译缓存。实际 mutator 固定 `--timeout-factor 60 --max-workers 1`，仅运行 Editor／Buffers／FileWatch 范围，跳过三个默认 ignored helper 的直接运行，其父测试照常运行；不含 fork 风暴夹具。
- [最终 scanner](checks/tools/mutator-scan-final.txt)显示两个 drop_draft 已无变异点。工具只对所选位点给出结果，不据此声称整个文件／P1 的全部变异都已验证。
- [crapper 最终输出](checks/tools/crapper-final-2.txt)：全部本轮改动函数与测试 CC ≤ 2；缺少新 Rust llvm-cov 报告时按 0% 覆盖保守计，CRAP 上界 ≤ 6，均 < 10。没有重建插桩覆盖率，不把该 0% 称作实测。首次 CC 4 的 symlink 用例已改为顺序表达两种状态，并共享恢复不变量断言；历史输出保留。
- [dryer 最终输出](checks/tools/dryer-final-2.txt)：阈值 0.8 下仅两处未改动的 version helper 为 score 1.00；新建／改动函数无重复候选。[原函数哈希](checks/tools/existing-duplicate.json)确认二者自固定起点未变。该既有 helper 重复未处理，不扩成其他票的重构。
- [工具与运行时版本](checks/tools/tool-versions.json)、[操作日志](LOG.md)、[暂存树输入](checks/code-commit-input.json)可回读；无伪造 coauthor。

## 首次完整 hook 的失败

[首次输出](checks/pre-commit-code.txt)在同一暂存树 `0dbc37cb8dc65692ddc6ab6af56013ef076439cb` 上失败：协议、格式、类型、Clippy、前端 320、Gateway 48、工具夹具 106 通过；宿主 694 passed／1 failed／15 ignored。唯一失败是未改动的 `gateway::tests::real_gateway_connects_on_pinned_node_and_declares_the_pi_sdk_it_loaded`，连接成功后的 shutdown 进程组存活断言未通过。

[失败后的孤儿审计](checks/orphans-after-hook-failure.json)为 0，日志中的 PID 63125 已不存在；[该用例聚焦复跑](checks/gateway-hook-failure-focus/receipt.json)一次 PASS。根因未证明，未修改 Gateway 或其他票。首个失败保留，不当作本票 RED，也不以聚焦通过替代最终完整检查。

## 最终代码提交与完整检查

代码提交为 `17f1f7cc9b65d686f88c97b2b32553e64daf1ac5`。同一暂存树第二次 hook 的完整 `pnpm check` [PASS](checks/pre-commit-code-2.txt)：宿主 695 passed／15 默认 ignored，前端 320、Gateway 48、工具夹具 106，其他 Rust workspace 检查也通过。原失败的 Gateway 用例在此次完整检查中通过；未改源码来获得重试通过。[暂存树输入](checks/code-commit-input.json)对应树 `0dbc37cb8dc65692ddc6ab6af56013ef076439cb`；该次 hook 读取的产品与测试输入全部属于代码提交。

收尾曾审计到本树 `crates/platform` 下的 `sleep 60` 夹具孤儿，[记录保留](checks/orphans-final.json)。按 PID 再核对身份时它已自然退出，[处置记录](checks/orphan-individual-term.json)中的 signal 为 null；未发送清理信号。[最终审计](checks/orphans-after-term.json)为 0。工作树保留热缓存供协调者后续复核，没有清理其他工作树或用户进程。

## 适用限制

新增宿主测试收到的草稿文本与当前 Monaco `setEOL/getValue` 路径的规范化结果一致，但本轮未执行 Monaco／原生 WebView。GIF 用例只证明按字节签名分类，不证明图片体可解码或真实预览渲染。根路径单独变化使用公开 follow 接口的 WorkspaceView；正常同路径新身份场景则通过实际 Workbench 登记与真实 FSEvents。

本轮未启动原生应用，未访问默认开发数据区、真实模型／凭证、Keychain、签名或 TCC。原生强退恢复、系统面板、实际丢失 FSEvents、全键盘与 VoiceOver 等原记录的适用限制保留；没有将合成／宿主测试升级为当前构建的原生验收。原有草稿 400 ms 窗口、容量／保留期与更广范围的交接不在本轮修改中。完整阶段验收及关闭由协调者负责。
