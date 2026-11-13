# 87 行动日志

- 2026-11-14：读取 SESSION、项目工程约定、票 87/86 及 21/25/41 决议；加载 implement-spec、ub-mode、tdd。仅本地实现与自动验收。
- 从 int/p2-git-86 `101da0f85` 创建 ticket/87-git-environment-and-agent-convention，核对它包含指定 `02d829f` 基线。未修改主工作树。
- 定位共享命令环境入口 SupervisorHub::authorize 与 Pi SYSTEM_PROMPT；计划用真实 Run/终端夹具验证。所有测试 Git 配置使用合成账户目录。
- 与票 88 对齐 git2 `=0.21.0`，关闭默认特性，仅 vendored-libgit2。原始证据保存在 `/Users/nineofour/Durio-artifacts/p2-git-86/87/`，不依赖待删工作树。
- 首个 prompt-red 的失败在请求字段 `instructions` 缺失，属于断言入口错误，不能充当有效 RED；已保留原件，取消未启动的 GREEN，撤回提示词编辑。按既有 Gateway 测试的实际 Responses `input` system/developer 消息结构修正，再运行 prompt-red-valid。
- 依赖用 frozen/offline pnpm 安装；随包运行时用 APFS clone 复制既有固定产物，避免符号链接成为未跟踪产品文件。
- prompt-red-valid 命中实际 system 消息缺少约定；补入固定约定后 prompt-green PASS。environment-red 两个真实入口均报告 `NOSYSTEM=MISSING / GLOBAL=MISSING`，有效失败已保存。
- 在共享 authorize 中生成每次独立的 Git 配置、补入两项 Git 环境变量、按 Result 传播准备失败；账户配置只由 git2 解析，按 XDG→global 优先级仅复制身份字段。将既有监督器/终端/宿主测试夹具改用合成主目录，防止新读取能力接触真实全局配置。
- 初次构建 git2 通过。已核对固定 libgit2 源码：不存在的配置文件会自然返回空配置，而不可读文件返回 NotFound；将用额外失败路径验证避免把读取失败冒充缺少身份。
- unreadable-red 真实 chmod 000 后命令仍启动，命中预期错误；移除文件层 NotFound 吞错后，environment-green-after-read-error 3/3 PASS（包含不可读、语法无效与非 UTF-8 身份三种拒绝）。
- 补足现有探针：用合成系统配置验证 NOSYSTEM 的实际效果；覆盖 XDG 身份回退、同时存活的终端配置互不覆盖，以及执行侧目录不可用时拒绝启动。仅扩展公共终端／Run 接缝，不添加私有函数测试。
- environment-complete 中四项通过，执行目录失败夹具因自检收束仍占临时子目录而在 remove_dir 提前失败；保留原件，不计行为失败。改用父目录 chmod 0500 制造真实创建拒绝并随后恢复权限，避免依赖异步目录清理时间。
- Attack the Premise：执行目录夹具的两次检查都依赖「终端会在 authorize 才发现不可写」这一假设；实际监督器启动也持有目录准备责任，能更早拒绝。移除对内部阶段文案的绑定，断言真实 Permission denied、没有命令副作用。environment-final 的原始失败保留；产品未因夹具失败改动。
- dryer 对四份相关产品源运行，未发现 ≥0.8 重复候选；依赖 feature 树证明 HTTPS/SSH 未启用。首次覆盖率调用把测试筛选词放在 cargo llvm-cov 的 `--` 之前，工具拒绝参数（没有执行测试）；保留 coverage-green 的原始记录，按本机 0.9.1 帮助改正参数位置。
- 更正后的仪器化运行 5/5 通过，但 LCOV 输出父目录未建导致导出失败；建立目录后直接 `cargo llvm-cov report` 成功导出旧 profile，没有重跑这五项。初次 CRAP 全部变更产品函数 <10（最高 terminal.prepare 9.19）。补测受环境数组变更影响的既有 shell 入口，并按 cargo-llvm-cov [官方默认排除规则](https://github.com/taiki-e/cargo-llvm-cov#exclude-file-from-coverage) 关闭 tests 路径排除，以便交回同时列出外置测试函数的测量。
- mutator 实际完成：global 的两项 force false→true 存活；copy_identity 的 ==→!= 杀死。两项存活按固定 libgit2 1.9.7 的 add_instance 源码证明等价：force 仅移除同层已存在 backend，本函数从 Config::new 开始，XDG 与 Global 层各仅添加一次。原始 metrics、输出、源码摘录与原源码 SHA-256 已保存。
- 11 项行为变异逐项用 check:evidence 原始基线／变异／compare 证明 KILLED，详表见交付记录；恢复后逐文件对照 baseline inputs 哈希，全部原样。没有把工具标签或编译失败冒充有效杀死。
- 产品源格式检查与差异检查通过，暂存 15 个产品／测试／依赖文件；本地提交经 heavy.sh，保留既有 pre-commit 的完整 pnpm check，显式 --no-gpg-sign 避免触及真实签名身份。票据与最终证据另做文档提交。
- coverage-shell 补充用例 1/1 PASS；crapper 对实际差异计入的 23 个函数全部 <10，最高 9.1871。源代码 hash 再次与 mutation-baseline 全部相符；57 个原始覆盖文件及仪器化测试二进制已转存持久目录。
- 完整 pnpm check PASS：Rust 1137/0/26（宿主 1005/0/22）、desktop 431、gateway 48、fixtures 145；产品提交 33a327e0c7e81867dbb5650167547dafcec47546 完成，无跳过 hook。更新票 87 的逐项验收与交付索引，保持 open，等 merger 集成后关闭。

## Fresh 实现者第二次尝试（2026-11-14）

- 接管干净分支 HEAD `2d5bbe817bebdf98020ebd767ce2d59c98c6d520`；INT 已含在来源中，原始 merger 全量失败和十次聚焦通过均保留。
- 先只补 `Asking::output` 的失败诊断，仍要求输出存在，不放宽任何断言。目标是从原宿主并发测试范围定位被二次 panic 隐藏的 ToolCall 状态；无产品行为变更。所有新原件保存在 `/Users/nineofour/Durio-artifacts/p2-git-86/87/attempt-2/`。
- `host-repro-01` 误用了本包不存在的 `--lib` 目标，COMPILE_ERROR，原件保留且不计 RED。修正后的 `host-repro-02` 完整宿主 1005 passed / 0 failed / 22 ignored；计划为 red，所以 CLI exit 1 表示未观察到预期失败，receipt 的实际测试结论为 PASS。该样本不能证明原失败已解决。
- 启动最多 25 轮的 jobs＋services 并发组复现，默认测试线程数、每轮独立 heavy 锁、4 GiB 门槛、非 PASS 即停止；只改变测试范围，不改产品、不放宽断言。
- 有界 25 轮 jobs＋services 全部 27/27 PASS，未复现。协调者明确：停止该重复，完整范围最多补 2 次且首次 PASS 后不重复；可用提交 hook 的完整检查。原失败未定因如实列为限制，不猜测修改产品、不新增无限根因门槛。仅交回有独立价值的诊断修正与必要证据。
- 诊断修正不改变任何 ToolCall 判定、等待或断言，只在原有 output 必须存在的断言失败时带上完整 ToolCall。准备针对这一函数采集覆盖率，并以临时端口占用注入验证无输出拒绝时原因可见；该注入是诊断验证，不是原故障的根因复现或新增产品 RED。
- `diagnostic-coverage` 原失败目标在最终代码上 GREEN；crapper 的 `Asking::output` CC=1、行覆盖率=100%、CRAP=1；dryer 无 ≥0.8。mutator 实际运行按内建规则跳过测试路径，保留 `mutator.txt`，不声称有运行中的变异被杀死。24 份原始覆盖率/profile/测试二进制已持久保全。
- 临时端口占用注入使原目标仍严格失败，`diagnostic-probe` 的 TEST_FAILED 保留 NotStarted、完整端口占用原因及 start_command 调用栈；源差异和原件保存，随后逐字节还原 jobs.rs 并 touch。该证据仅验证诊断可见性，不把注入故障归因为历史失败，也不当作产品行为 RED。
- `cargo fmt --all --check`、`git diff --check` 通过；只暂存诊断修正，经 heavy.sh 提交并由现有 hook 运行完整 pnpm check。
- 诊断提交 `a1f22f1856626d5c86436396ede982218e5c4ffe` 完成。hook 完整 `pnpm check` PASS：Rust 1137/0/26，desktop 442、gateway 48、fixtures 145。外层 receipt 保留 SOURCE_CHANGED：仅因 git commit 改变 HEAD，365 项输入前后 hash 全相同；独立 `commit-check-audit.json` 保存这一核对，没有修改原 receipt 或重跑已通过的完整检查。
- `evidence-applicability.json` 对照第一轮 208 项输入，只有诊断文件不同；原 Git 产品实现及其 RED／GREEN／度量／变异按原范围复用。更新本票及交付，明确原集成失败未定因与 mutator 跳过测试路径；保持 open，不更新共享 README／SYNC 或其他票，由 merger 继续。

## 第二次 merger（2026-11-14）

- 审计两轮219＋163原件、66receipt、有效RED/GREEN/度量/变异及最新完整hook输入适用性；保留历史单次失败未定因与工具跳过限制。
- 来源已含INT，正常no-op同步后快进INT到7e022bd32；heavy锁内独立构建后稳定GREEN36/36，211输入前后相同，没有新增产品修改。
- 27份当前ignored原件均有持久同字节副本；来源干净且lsof无占用后正常回收，分支保留，空间增加7,612,583,936 bytes（受并发活动影响）。
- 满足明确关票条件后技术关闭待用户接受，更新共享状态与86 Comments；41/p2.md未改。详情及原始行动日志见MERGER.md与merger-retry-20261114/ACTIONS.md。
