# 票 63 独立版本与恢复记录复核日志

- 2026-11-06：从 `81d567df9ff66d88989f32e5e519c63c28eb76df` 建立 `codex/p1-fix-63-sweep`，初始身份与工作区干净已核对。
- 已读取 AGENTS、testing／domain／research／issue-tracker、父票 47、责任票 63、领域 09 与存储 ADR；应用 ub-mode 与 tdd。
- 59 仍 open；本轮只推进独立版本／存储和受控 Restore 入口覆盖，不宣称整票 ready／关闭。
- 冻结来源为 `p1-coordinator/mutator-sweep-1/summary/resume-2/`。五处同毫秒存活不构成当前产品写错证明，按真实 Review／Restore／Editor 调用后确定性放置记录时间来补覆盖。
- 不运行模型、真实凭证、Keychain、签名、TCC 或原生应用；不修改 72 的结果守卫／持久恢复逻辑。
- Rust 使用本树绝对热 `target/`，单 worker、60×，另设至少 180 秒编译下限；超时、信号、编译失败与有断言失败分别记录。
- 首次测试枚举把多个过滤词放在 cargo 参数侧，CLI 拒绝（未运行测试）；原输出保留 `checks/prepare-list-attempt-1.txt`，改为 libtest 过滤参数。
- 第二次枚举误用 `--lib`（desktop 是 bin target），未运行测试；保留 `checks/prepare-list-attempt-2.txt`，后续使用 package 既有 bin target。
- 新增五个真实入口同毫秒场景，首个 36 用例基线 PASS；dryer 首次识别两个保存场景 0.90 重复，提取共有夹具后复核，原指标输出保留。产品逻辑尚无变更，不将补测变异失败追认为实现前 RED。
- 五个冻结存活的 canonical 均 KILLED，源码原字节恢复后 36／36 PASS。499 使用同一 mutant 回执新增 tie 专属诊断比较，killedBy 明确为捕获后的保存／恢复同毫秒用例；未重复执行确定性测试。
- 修正口径另发现两个真实存活：503 父目录可写位 `0→1`，559 重命名写后核对 `&&→||`。前者缺预检已只读场景；后者既有 Err 路径不能覆盖成功写入后的两边读回。协调者同意 cfg(test) after_write 接缝，补实际 put/remove 后的外部版本交错，并观察磁盘事实与持久恢复状态；当前批次保持输入不变，补测在其结束后进行。
- 58 位点初批完整结束：restore 37 TEST_FAILED／2 SURVIVED，store 15 TEST_FAILED／2 COMPILE_FAILED，host 2 COMPILE_FAILED。61份起止输出 SHA 全部一致，三个基线均36 PASS，无超时／信号／TERM／BLOCKED。布尔match未穷尽与host tuple类型错误共4个编译无效，未算KILLED。现冻结初批，开始补两个存活。
- 补测首个基线编译失败：把公开 ReviewFile.change 误写成内部 Change.kind，E0609，无测试运行，未算 RED。旧回执和该版测试源已保留，按协议字段修正后在全新 manual-followup-2 目录重跑。
- LLVM 插桩运行38测试全部通过，但 LCOV 输出父目录未建立，报告导出失败。receipt 工具按错误字符串分类为 COMPILE_ERROR，实际编译已完成；原始stdout/stderr保留。建立输出目录后只用 llvm-cov report 导出已生成profile，不重跑确定性测试。
- 当前LLVM报告：restore产品函数全部CRAP<10，write=8.4、最高placement=9.2；dryer无重复。新重命名测试因工具不计async测试覆盖显示CC3/CRAP12，改为两个独立字面量用例表，去掉测试内条件推导，CC2（CRAP最坏6）。生产函数与其执行路径未变，复用8.4覆盖结果；对该测试的新表结构另取38项基线/重命名canonical/恢复检查。
- 本地代码提交 `48e1057205b9b83117a9d289d071e380ea7064c8`，staged tree 与实际提交一致，正常 pnpm check PASS（RUST_TEST_THREADS=4）；原始输出和监督身份保留。只补责任票与本交付记录，State继续open，等待最终merger核对59/72。
- 收尾初次cwd盘点见一个平台测试目录的sleep PID70031；发信号前按PID/启动时间/cwd复核时已经退出，ps/lsof均无该PID，未发任何清理信号；原盘点与复核保留，另取第二次全量cwd盘点。仅记录观察，不据此推断新的产品收束缺陷。
