# 55 controller v2 静态修正日志

## 2026-11-07

- root 审阅两个真实 FQN 与资源 proof 后指出：v1 的 `os.execvpe` 把 Cargo 直接交给项目 900000ms timer，实际 timer 可能发进程组信号；README 声明 timeout 非 K 无法约束信号。这次只修 controller／audit，fixture、产品与 probe 不变。
- 从已知 clean 的本分支正常 FF 到 `49ef6d51b8747cd5f474fe06a66cb97a6af64c74`。稀疏规则让旧 tracked 55 归档暂不物化，首次快照读文件失败；随后只把本责任 55 目录加入 sparse patterns，旧 Git 原字节恢复，没有物化 D57 大归档。首次 `sparse-checkout add --no-cone` 不支持该选项，按工具 usage 去掉它，保留既有 non-cone 模式。
- 从固定 Git `021a6d84` 保存 61 已实际使用过的 rebind command／audit 原字节与 SHA，作为本次策略来源；没有读取其正在运行的 worker 或共享 target。
- 在任何 metadata 更新前，保存本 worker 原 `.measurement55` 的 10 份文件及 SHA／mode／大小到 `previous-ignored-metadata/`，包括先前 sealed `8c712724` binding 与 v1 controller。旧 bound1／2／3、根级 v1 controller／audit 及其归档清单均保持原字节。
- 新 controller 保留 source／runtime／tool／短 TMP／exact FQN／single-point gates，新增单独 root 窗口 scope。外层 evidence timer 改最大 2147483647ms；内层普通 Popen poll 900s，捕获本次 Cargo 及后代的正 PID、ps start、父链与 cwd。
- timeout／interrupt 才进入逐 PID TERM。每次发送前重新核对当前 PID/start、原始父边与整个捕获父链、允许且未变化的 cwd；不确定就保留。没有 process-group signal、SIGKILL 或升级；正常 Cargo 退出留下的已捕获进程只记 INVALID，不额外清理。
- 新 audit 要求同一唯一 FQN 的 captured resource proof，真实 controller source-bound／command-started／command-complete，普通实际 exit 与 signals0；compile／timeout／interrupt／scope／drift／fixture 无效不能给 K。有效非零测试失败保留为业务断言失败，未变异 baseline 失败必须停该组。

后续静态安装、核对与普通 archive commit 的真实结果追加于本版记录；本轮尚未运行 Rust、fixture、ps/lsof 跟踪或信号路径。

- 新模板的 6 份 Python 文件（含两份固定来源）AST 解析通过。一次工具编排在文档写入后因 JS 局部变量 `r` 未定义而没有启动 AST 命令，随后以完整路径执行；没有源码或运行时副作用。
- `prepare_controller.py` 在全新 `bound-7511556b-4` exit 0。安装前后逐 SHA／mode 核对同一 293 源文件、22000 私有依赖文件及 595 个链接，重验旧归档 198 份原件；只替换 command/audit/binding metadata 并新增默认拒绝的 root scope。没有 runtime clone、fixture 或 target 访问。
- `static-check.json` 为 `STATIC_CONTROLLER_V2_PASS_NOT_RUNTIME_EVIDENCE`：AST 无 execvpe／group signal／SIGKILL，只允许守卫后的一个逐 PID SIGTERM 发送点；6 个计划的外 timer 最大，2 个 compare 与 exact FQN／point scope 保留；source/runtime/tool/短 TMP gate 与默认 execution_refused/125 通过。没有运行 ps/lsof、Popen、信号或 timeout 路径。
- 项目 documents 入口 `SKIP`，checked 0、failed 0、excluded 2，归档不冒充维护文档格式化 PASS。当前 tracked 产品与 751 的相关产品／锁文件逐 Git diff 相同；未新增产品修改。
- 按 root 授权准备普通 archive commit，仅暂存本版 controller 和新 bound。实际 hook 输出、提交 SHA、clean 与提交后 seal/default125 回执放在 ignored `.metrics/measurement55/closeout-v2/`；本记录不预写未知提交身份。
- 首次 authored 差异检查在调用 git commit 之前发现新 command 的 EOF 多一个空行；首次失败原件保存在 `closeout-v2/authored-whitespace.json`。仅规范这一个新文件的最终换行，并刷新本次未提交 bound4 的 controller SHA、diff 与安装回执（旧 bound1／2／3不改）；`whitespace-respin.json` 保存前后 SHA。更新后的 `static-check-final.json` 再次通过 AST、原字节绑定和 gate125，无 Rust／fixture／进程跟踪／信号调用。
