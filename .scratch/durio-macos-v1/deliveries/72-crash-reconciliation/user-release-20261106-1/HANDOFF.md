# 72-A 当前执行状态（2026-11-06）

唯一工作树 `/Users/nineofour/.codex/worktrees/durio-p1-72-user-release/Durio-desktop`，branch `codex/p1-72-user-release-integrated`，HEAD ee47848f95a3a4e659c269df0ac9d7031f0c43de。72-A产品WIP未提交，仅store.rs暂存；其余必要文件未暂存/新增。root最新集成e937782121452d7750a5af9603b7a43af37e8bf0自ee478起仅元数据；完整hook前保护并FF，M1–35/M36原字节保持。72仍open，只由独立merger结算。

原实现、域边界、有效RED/GREEN、128次实际/108唯一PASS（含20重复Restore与3额外BlobStore）的范围偏差与LLVM/CRAP见IMPLEMENTATION.md、QUALITY.md、LOG-continued.md及checks。不能重跑108定向集。原harness6ff及产品161编译输入原字节不变。UI6新有效KILLED+17未变复用；Rust五个安全行为mutation的脚本/选择依据已落盘，尚未执行，待原生完成后独占Rust窗口。当前dryer七个原候选归属已解释，不能声称零候选。

Host signal-spy-darwin实际PASS：单名exact ignored测试1 PASS，真实ownPID signal0阳性一行；确认marker覆盖confirm到真实lease可用，确认log零字节；shutdown在marker外。旧SDK编译失败和RTLD_NEXT observer递归abort保留，不算产品RED或零信号。

原生依次保留：v1账户范围遗漏（未launch/seed）；v2-account guard4/launcher7/build PASS，适配热seed1 PASS，但首次App PID89832因SHORT控制socket111/108字节超SUN_LEN而setup panic/自然abort-6，wait/reap和已知路径进程候选0。未查询App/进UI/确认，立即禁用v2 marker。默认区、真实账户home/Keychain均未被本轮启动访问；Host前account适配guard已通过。原有开发文档不再作“整轮无命令”声明：成功启动将保留4条synthetic隔离自检命令。

当前新v3-short-id：`native-plan-short-id-1/ACTUAL-ACTIONS.md`、source-binding/test-shell.patch/compiled-source-binding/control_native.py；实际bundle `/private/tmp/durio-t72-user-release-20261106-1/Durio72A.app`，ID app.durio.t72a1106，marker v3-short-id，独立新data/cache尚未seed。Platform测试壳固定account-home（区别HOME），guard5/launcher8/no-sign build/prepare实际PASS，SHORT Hub90/Gateway87字节，BASE118/115与多字节超长在Host前拒绝。新app f2764d61…；热harness acc40e8e…独立保留在target/native72a-short-id-harness-1，seed计划只用clone。实际绑定checks/native-bundle-short-id-prepared-1/binding.json已交root启动前复核，尚未获得新的v3启动回信。

原v1/v2实际包、disabled markers/launchers、原始marker与所有首次binding/raw留存。保留偏差：native-guard driver未clone早期1a43/65e测试artifact，下次同package cargo test覆盖同一路径，旧源/hash/receipt/raw仍在，不声称旧native harness字节仍在；产品全部旧harness/6ff克隆未受影响。详checks/native-short-id-harness-preservation-1.json。

下一步：root核对v3实际绑定后热seed→先保存seed DB/计数→三次受管原生观察/正常Cmd-Q+wait（退出后不query）→禁用v3 marker负例；只合成对象，无模型/真实命令重放/凭证/默认数据。之后五个Rust变异有效比较、恢复GREEN，保护FF最新int、正常完整hook与本地产品提交，独立merger接管。旧失败不得覆写，mutation依赖exec必须明确检查exit_code===0。无push/main/GitHub/真实凭证/签名/TCC/默认数据读取修复。
