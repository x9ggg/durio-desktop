# P1 Rust mutator sweep 1

本地测量归档，原始材料保留。当前冻结产品候选是 `1d17fb81b577c2037f75a1b58d2f0882b292b362`；归档不声明 P1 已验收，不修改产品或 tracker，不推送。

- [续跑 1 总览](summary/resume-1/README.md)：逐票 50–69 历史批次、有效性与源码漂移。
- [50／51 手工结果](summary/resume-1/50-51-manual.md)：14 个原存活全部重现、6 个 KILLED 抽样捕获断言失败；恢复后 56 测试通过。
- `checks/freeze-recompare-resume1/manifest.json`：冻结前重新回读原始产物并重做 20 个比较，结果 14 SURVIVED／6 KILLED 均与原报告一致。
- `checks/attrib-1d17fb81.json`：从固定 Git 源码用 mutator 的 `sites_in_file` 扫描；不读取临时被手工变异的工作区字节。旧归属和旧批次绑定原基线，未覆盖改写。
- `checks/orphans-before-freeze-resume1-2.json`：可读取 cwd 的 649 个 PPID 1 进程中，没有 cwd 属于本 worktree 的记录；系统或其他用户不可读的 cwd 不推断归属。未发清理信号，七个遗留 probe 保留。

旧 cap/cap2 会对进程组发 SIGKILL，因此只保留，不在续跑调用。新 `scripts/mutator-safe-resume1.py` 只向捕获了后代链与启动时间的单个 PID 发送 TERM；正常退出和超时两项冒烟通过，原始日志在 `checks/safety-smoke-resume1-2.jsonl*`。首次冒烟因未回收僵尸而误报 BLOCKED，原日志保留；已改为回收直属子进程并按进程状态区分僵尸。该工具还未用于长批次；会产生忽略 TERM 的 fork 风暴测试仍需排除或另获可监督回收条件。

后续重点：补齐 53–56 的 ENOSPC／中断，62／63 与 run_manager 的缺失批次，61／64 的改动行；57–60 的超时与编译失败仍不是有效杀死。67／69 的旧存活已另有修复交付，不能据此再次重开。52 交专属执行者复核。
