# 动作记录

1. 读取适用 AGENTS、testing／domain／research／issue-tracker、领域词汇和相关 ADR、P1／#61 票及指定技能；保持本轮仅测量准备的授权边界。
2. 回读精确 remaining62 台账、有限设计与 F1 的已完成归档；复用 30 个有效 K，尤其 F1 四点，不重新运行。
3. 从干净的 INT `017b0a5b` 新建 `codex/p1-61-remaining-prep-20261107` 和独立 worktree。初始全量历史物化后只收窄本树自己的 sparse checkout；没有删除其他树／证据／cache。一次回报 sparse 后 free bytes `4,737,073,152`。
4. 静态读源后收敛为 8 点／5 真实入口场景；明确剩余 12 点的来源、FIFO／lane 夹具和编译证据限制，不把私调、超时或 AST 解析当成有效测量。
5. 写入 F1 观察／合成 home 基础与新的消费观察、F2 fixture、资源 helper、单阶段 wrapper／audit／execute／prepare／seal／静态核对工具；所有实际 fixture 改动只应用于本树 ignored worker。
6. 组装 `bound-017b0a5b-1`：333 源文件，20 点重映射，21 同参数计划，私有 APFS runtime 21,999 文件／597 链接；原安装树逐文件和链接复核后 clone，只在私有副本重定向 shim 和协议链接。未下载、安装、运行 Rust／夹具。
7. 第一次静态核对 PASS：20 个补丁在 baseline 的正向和独立源快照反向检查、完整 source／runtime hash／mode／link、Rust AST 和 Python AST、5 个 FQN／21 个同参数计划；execute 入口实际以 125 拒绝，无输出目录／Cargo／证据运行。
8. 收到 root 对 F2 终态契约的明确要求：增加独立真实入口回归，正常 cleanup 后断言未派发 ToolCall `NotStarted`；同时保留在 r29 变异用例中。独立回归有效 RED 将停止 F2，不能把 `Running` 当成正确契约或弱化要求。本阶段未执行。
9. 保留第一轮全部原件；新建 `bound-017b0a5b-2` 绑定收紧后的 fixture，增加独立回归及 F2 的 PASS 前置门槛、22 个有限计划和8 个具体 compare 命令。最终静态结果另存，不覆盖第一轮。
   最终静态核对为 `STATIC_PASS_NOT_COMPILED_OR_RUN`：333 个源文件、21,999 个运行时文件、597 个链接、20 个正反补丁、22 个同参数计划和 6 个 FQN。执行入口实际拒绝 125，没有创建运行输出目录。文档入口为 SKIP，原因是本次仅有按仓库规则排除的交付归档 Markdown；没有受维护 Markdown 修改。
10. 最终只检查静态产物和文档／差异，正常本地提交纯准备档案；提交后只在 ignored worker 写实际 HEAD seal，授权仍为 false。具体提交与检查结果由交接回报给 root；root 负责后续新产品 tip 重绑、实际执行与最终独立审阅。

没有 Cargo／rustc／rustfmt／full／native／fixture／真实模型／Keychain／系统证书或签名／TCC／默认开发数据操作，也没有共享 Rust target 访问或清理。
