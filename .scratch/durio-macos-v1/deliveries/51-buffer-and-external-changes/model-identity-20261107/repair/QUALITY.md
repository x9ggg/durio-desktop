# 质量范围与来源

产品已提交为 `b59a254dcf991c16483cfde7345e537ea5a0080f`，最终产品树 `55a476e41e16938f0e17e87464bcfcb36def57c1`，已合入集成 `f426bf4d`。首次冻结暂存树为 `cfdcaf5e`（基于 `55028e68`）；两次追加集成都只含档案／README／SYNC，9 个产品／测试与 71 个检查输入字节不变。9 个产品／测试文件及依赖绑定、最终 71 个检查输入的 SHA 见 [23-source-audit-before-hook.json](checks/23-source-audit-before-hook.json)；全部与 [18-frontend-coverage](checks/18-frontend-coverage/receipt.json) 输入逐字节一致。仅 .scratch README／SYNC 的集成更新不改变这批输入。没有 Rust 产品改动。

完整前端为 367/367 PASS；当前 Node 类型检查 [25-current-typecheck](checks/25-current-typecheck/receipt.json) PASS。[22-crapper](checks/22-crapper.txt) 使用本轮当前源的实际覆盖率，所有检查函数均低于 10，最高 `carry` 9.6；改名入口提炼后 `moved` 为 8.2。范围包含三个产品模块、新 Binding 接线测试／Monaco 外部替身与适配后的跨层 Node fixture。[22-dryer](checks/22-dryer.txt) 对所有相关产品、改动测试与 fixture 在 0.8 阈值无候选。LCOV 与摘要保存在 checks/22-frontend*，未复用旧源的聚合覆盖率。

实际 mutator 的最终范围为 17 个明确的模型身份、保存完成与关闭行为目标，baseline 与每个 mutant 使用同一 argv、expectedTests、输入范围、环境和 Node。它发现并执行了 19 个选定位点；每份普通源副本保留真实输入、原始输出、source mutation 与严格 compare：

| 范围 | 最终严格结论 |
| --- | --- |
| [20-focused-editorView](checks/20-focused-editorView/summary.json) | 15/15 KILLED |
| [20-focused-monacoBinding](checks/20-focused-monacoBinding/summary.json) | 3/3 KILLED |
| [20-focused-turnContextView](checks/20-focused-turnContextView/summary.json) | 1/1 KILLED |

这不是整个模块所有扫描候选都已运行的声明。选择范围和完整 scan 原件保留在 12／13-selection、13-mutator-scan 与工具原始输出中。对已选行为的基线与变异没有换用不同的测试过滤条件；每份 compare 都核对其自己的先行通过基线与原始目标诊断。

[21-manual](checks/21-manual/summary.json) 另外在完整 367 项测试范围，使用普通源码副本删除生命周期分配／回调入口／snapshot 采用检查等 11 个独立接口条件，全部严格 KILLED。覆盖新开身份重置、改名目标模型冲突、迟到 loaded／edited、save／persist／saveAs／close 旧 snapshot、磁盘 check 完成窗口、snapshot 身份写入与迟到 disposed callback。最后恢复运行 PASS，工具从未改写产品源。定义与执行脚本保存在 scripts/；baseline 源归档、变异源码和 raw 输出均保留。运行时错误只在实际目标完成并给出相应失败诊断时按行为失败计入；编译／启动／超时／零命中不计 K。

保留全部早期结果：12 轮严格为 6 K／9 INVALID／2 S；14 的 editor 为 7 K／8 INVALID、Binding 为 2 K／1 S；16 的 editor 为 12 K／3 INVALID；19 的 editor 为 14 K／1 INVALID。外部工具将超时打印成 KILLED 的情况没有采用。最初存活的旧 snapshot 改名分支和空模型的迟到 callback 已补独立行为，在最终实际工具中有效被杀；只针对 Tab 对象或 undefined 的 `?? → ||` 原存活保留，已删除对单 key 核对结果的冗余 key 查找／fallback。完整 suite 某些破坏关闭流程的变异会进入原夹具等待，最终采用声明范围内的有效断言失败证明，不把 timeout 追认为 K。

正常 product commit hook 最终 [32](checks/32-normal-hook-assets-ready/result.json) 完整 PASS，原 stdout/stderr 与确切 argv／显式环境均保存：Node 367／48／125 全通过；Rust 923 PASS／0 FAIL／25 ignored。没有手工预跑 full check。28 的 PNPM error 入口拒绝没有启动子检查；30 的工具夹具是 118 PASS／7 FAIL，根因为缺 Codex 固定资源，后续 chmod 失败是次生结果，Rust unit 尚未启动。两份失败原件不覆盖。

[29 私有安装修复](checks/29-private-install/after.json) 保留 error 校验，offline/frozen/ignore-scripts/clone-or-copy 只写私有树。实测 before 有 605 条私有 resolve 链接及锁／manifest／产品 SHA；正常 install 后只有 @types/node、esbuild 两条 root alias 新增，无既有链接移除或版本变化。没有先行采集全部包／shim／元数据 SHA，不倒填此证据。后置审计中 19984 个包代码文件与初始 APFS 来源 INT 的当前代码全部相同，82 shim／3 元数据摘要、实际 resolve 与版本均已保存；32 在现安装上重验所有 Node 范围。

[31 运行资源 manifest](checks/31-runtime-assets/manifest.json) 绑定 74 cf40cb3e 的 8 个固定文件／许可与 runtime-lock SHA，逐文件 copy/hash 后调用产品 verifyRuntimes 纯校验，没有执行 Codex、下载、签名或系统信任操作。32 的 input-binding 明确 linkage 文件在 launch 后写入，31 manifest 与 verify 调用则发生在同次工具命令的 hook 之前，不伪造提前快照。

[27 共享 target 准备](checks/27-warmtarget-before/source-and-fingerprints.json) 对完整 Rust 源 union 逐字节比较，仅 desktop/protocol 两本地包有 25 个路径差异；只对两包 dry-run（70 文件／360.2MiB）后失效。旧实际 worker SHA544a8326…已 gzip 保存并解压复核，不只保留 fingerprint。最终 [33 binary/源码绑定](checks/33-normal-hook-binding/result.json) 记录 20 个真实执行 executable 的 SHA，desktop worker SHA21873fcf…含自身 manifest literal、没有 73 app-manifest literal；必要 desktop/protocol executable 已冻结。没有全 target／外部依赖 clean，也没有复制完整 target。

[release](checks/33-normal-hook-binding/release.json) 在源码／产物保存完成后确认执行者 0、lsof stdout/stderr 空且 exit1（无匹配打开文件），窗口已归还。早期 process 文本 grep 的唯一匹配是自身审计 shell；两个 during 探针不充当完整进程追踪或释放证明。没有新增完整 GUI／Monaco 原生验收声明。

收尾 [26 进程审计](checks/26-orphan-audit-before.json) 找到 12 首轮外层终止后遗留的 9 个 Node 父进程及 9 个子进程。逐 PID 再核对 executable／启动时间／隔离源码 cwd 后，只对 9 个子进程发 TERM，其 9 个父进程随之退出；[最终复查](checks/26-orphan-audit-after.json) 无残留。[历史 raw 只读核对](checks/26-historical-raw-audit.json) 确认 12 中 9 份已完成 receipt 的 27 份 plan/stdout/stderr 仍与其原 SHA 全部一致，且均未受终止影响；受终止影响的另 9 个 run 从未有完成 receipt，旧 summary 已为 INVALID。它们没有终止前 raw 摘要，不能确定字节变化量，现有观测 hash 不替代 receipt，不追认为 K。没有覆盖任何旧 receipt、raw 或记录 hash；20／21 未因此重跑。
