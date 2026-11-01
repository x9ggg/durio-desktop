# 原型操作与验证日志

2026-11-01，Asia/Shanghai。只保留实际完成的动作及其目的；没有产品实现、提交或推送。

- 读取 wayfinder、prototype、ub-mode、领域／跟踪／研究约定，以及责任票、地图、隔离路线和相关 ADR；确认原型应以真实 macOS 行为回答可行性问题。HITL 准入不能由 agent 代答。
- 检查 Git dirty 状态、已有原型与本地认领；查询聊天列表未见另一活动推进者。沿用认领，保留既有 `lib/`、helper、依赖与其他未提交文件；新证据独立目录。
- 核对 macOS 27.2 arm64、Node 26.8.2、Git 2.54.0。默认 `xcrun --show-sdk-version` 失败，后仅读取 SDKSettings 元数据，未修系统配置或重编译。
- First Make it Work：先以实际 `/usr/bin/sandbox-exec` 运行允许路径／直接禁区／symlink／hardlink 四个读取对照，发现 hardlink 泄漏。原始 JSON 保存在 `experiments/file-gate-r1/`。
- 将安全预期写为可复现行为探针 `file-gate.mjs`，先验证失败而不是仅断言 profile 字符串。20 项覆盖实际内容和原 inode 写入效果；探针如发现边界失败必须非零退出。
- 一次简化 profile 尝试使阳性对照也 SIGABRT，记录 INCONCLUSIVE。两次放宽仍不能使阳性对照运行，停止围绕「必须先构造极简 profile」的前提继续调整；移除这一非必要任务，改用已有可运行 profile 的单变量 explicit-deny 对照。原失败与诊断 profiles 保留在 `file-gate-YbFxPs/`。
- Then Make it Right：补足原路径显式 deny、边界内新建 link 被拒、helper clean-fd 对照与 APFS clone 对照；有效主实验 `file-gate-6abSfv/` 有 13 项符合预期、7 项边界断言失败，控制有效，exit 2。没有为变绿而改授权规则。
- 为验证一次启动扫描是否足够，增加独立 `live-alias.mjs`：先等边界内进程 READY，再由宿主加入合成 alias。读写原 inode 仍成功，`live-alias-OUatpK/` exit 2。此为新增风险场景，不是为凑次数重复原实验。
- 查看代码签名元数据与可用 identity 名单；未使用任一身份、未读取密钥、未签名／公证／安装证书。记录系统程序签名和 helper ad-hoc；开发／发行构建未验证。
- Follow Practice：保存最终主实验的 source／binary snapshots 并核对 SHA-256；写 README／REPORT／LOG 与责任票、同步清单。按预定门控重开路线票；原型票等用户接受失败结论后才解决。
- 现有 profile／egress／network 代码未修改，未重跑其单元测试，也未把既有测试当作 OS 安全证据。当前工具集无 crapper／dryer／mutator；不声称执行过相关度量或变异工具。
- 实验均为短生命周期同步进程或 bounded live probe，关闭显式打开 fd；合成证据保留供复核，不清理其他工作树、未提交材料或用户资源。
- 收尾核验通过：两个新探针 `node --check`、`git diff --check`、240 条本地文档链接、票据状态／依赖与地图索引、最终证据及源码快照 SHA-256 一致。统计为 26 张 resolved／4 张 open／1 张 claimed。这些结构检查通过不改变安全门控 FAIL；没有重复运行已有效的行为实验。

- 2026-11-01 HITL 收尾：用户回复「接受」，在原型票 Answer 记录失败决议并设为 resolved／Assignee none；更新地图、README、SYNC 与报告当前状态，路线票保持 open、质量票保留对路线票的依赖。只做文档与状态更新，复用原有效实验，不重跑、不提交／推送。
