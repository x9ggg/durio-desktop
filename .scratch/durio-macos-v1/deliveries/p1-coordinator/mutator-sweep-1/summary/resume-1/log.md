# Rust mutator sweep 续跑日志

- 2026-11-06：读取 handoff、implementer brief、协调日志与工作树指令；唯一写者，保留旧产物。
- 分支 `codex/p1-mutator-sweep` 从 `65f557c6` fast-forward 到固定候选 `1d17fb81b577c2037f75a1b58d2f0882b292b362`；只有本交付目录未跟踪。
- 重新生成 `checks/resume-1-tally-original.json`，以原始输出和 `.caplog.d/*.out` 判断编译失败／用例失败／超时，未改写原始记录。
- 46 个旧批次中 35 个完整；其余 6 个 ENOSPC、4 个中断、1 个基线失败。54／55／56 没有有效完整批次。
- 不使用旧 cap/cap2（会向进程组 SIGKILL）。新手工复核只先跑不含 fork／监督器的 editor、buffers、file_watch 范围；共享原 `target/mutator-target`，串行施加变异，恢复原字节后 touch。
- 52 的十个存活交协调者指定独立 52 implementer 复核；本树不重复施加它们。
- 首次 50／51 手工队列继承旧脚本的名单缺陷：ignored helper 被列入 expectedTests，导致 INCOMPLETE／INVALID。原样保留，未作为有效结论。
- 修正名单后，基线 56 测试 PASS；14 个原存活全部重现。50 的 3 个、51 的 3 个 KILLED 抽样均捕获真实断言失败；全部 20 个比较在冻结前重新回读与验证原始哈希，结论一致。
- 有效队列尾部的 buffers.rs:110 是不存在的候选，脚本在改写前拒绝。此前 17 个有效比较不受影响；51 的三个准确候选另行完成。记录无效参数，不计入变异计数。
- 从固定 Git 源码重新生成归属：994 个变异点，保留新增加文件和未映射提交事实；没有在临时变异源码上扫描归属。
- 新监督器只按已捕获后代链与启动时间逐 PID TERM。首次冒烟把直属僵尸误当存活，已修正回收与 Z 状态判断；第二次正常退出和超时冒烟 PASS。没有使用 KILL／进程组信号；两个 TERM 对象均为本次自启冒烟 Python 进程，完整 PID 身份留在对应 JSONL。
- 恢复后 56 测试 PASS，产品路径 git diff 为空。未启动原生宿主、默认数据区、真实模型／Keychain／签名／TCC。
- 收尾 cwd 盘点分批读取 967 个 PPID 1 中可见的 649 个 cwd，没有本 worktree 记录；首个一次性过长 lsof 列表无输出，保留并用分批记录替代其判断。未清理任何遗留进程。
- 协调者以 1d24bb06 重开 50／51。本次先冻结原始材料与阶段报告，待回读提交后再续长批次。
