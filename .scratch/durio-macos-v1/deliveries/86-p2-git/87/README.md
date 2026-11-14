# 87：边界内 Git 环境与 Agent Git 约定

2026-11-14 当前状态：已并入 `int/p2-git-86` 并本地技术关闭（待用户接受），稳定集成 GREEN 36/36；[集成、限制与回收](MERGER.md)。以下保留两次实现交回时的历史记录；历史单次失败未定因的限制持续有效。

2026-11-14 第二次尝试追加：诊断提交 `a1f22f1856626d5c86436396ede982218e5c4ffe` 只增强测试夹具的缺输出报错；最新提交 hook 的完整 `pnpm check` PASS。历史集成失败仍未定因，保持 open；[第二次尝试、原始记录与适用性](ATTEMPT-2.md)说明有界复现、度量、外层记录器因提交改变 HEAD 而标 `SOURCE_CHANGED` 的区别。下文保留第一轮交付事实。

实施分支：`ticket/87-git-environment-and-agent-convention`。起点 `101da0f85`（包含指定 `02d829fcc949dd50e8da2da94be84eb95ce50741`）；产品提交 `33a327e0c7e81867dbb5650167547dafcec47546`，产品提交 tree `b01fcf01c219ef550299f01f4482a4095e8fad2d`。实现与本票自动验收已完成，交回 merger；此记录不代表已经集成或技术关闭。

## 下游接口

`SupervisorHub::authorize(run_id, workspace_root, basis)` 现在返回 `Result<Authorized, String>`。Run 的 `effective`、终端的 `prepare` 均传播失败；票 93 的面板执行入口也必须传播失败并拒绝派发，不可自行补默认配置或无边界执行。

统一入口按该命令的已登记 Workspace 根生成 `safe.directory`，为每次授权在 `exec/tmp/<run-or-instance>/` 创建独立配置文件，随既有监督器临时目录生命周期收回。配置路径与 `GIT_CONFIG_NOSYSTEM=1` 最后加入命令环境；Run、终端和将来的面板操作共用这个入口。

账户全局配置由 git2 解析：账户目录下 `.config/git/config` 为 XDG 优先级，`.gitconfig` 为 Global 优先级，正常 include 由读取库解释。只复制 `user.name` 和 `user.email`，缺少的项不生成；另写空 `credential.helper` 与当前 Workspace 的 `safe.directory`。仓库自己的 `.git/config` 仍由边界内 git 正常读取。

固定依赖与票 88 一致：`git2 =0.21.0`，`default-features = false`，仅 `vendored-libgit2`；锁文件含 libgit2-sys `0.18.8+1.9.7`、libz-sys `1.1.33`、jobserver `0.1.35`。合并重复声明时保留一份；不启用 HTTPS／SSH 传输。

## 当前证据

原始目录：`/Users/nineofour/Durio-artifacts/p2-git-86/87/`。

- `prompt-red-valid`：实际模型 system 消息缺少 Task 范围 Git 约定，有效 RED。
- `prompt-green`：真实 Gateway / Pi / 中继 / 假上游请求包含固定 Git 约定，PASS；P2 场景 15 的自动切片。
- `environment-red`：Run、终端都报告 `NOSYSTEM=MISSING / GLOBAL=MISSING`，有效 RED。
- `environment-green`：Run 真实提交作者正确，配置白名单与主目录访问拒绝通过；终端同配置及单项／全部缺身份通过。
- `prompt-red`：首次测试误读 Responses 字段，失败原因是 `Option::unwrap()`，无效 RED，原始记录保留。

`mutation-baseline` 是当前产品的完整 Git 切片 GREEN，包含 Run、终端、缺失／无效身份、并发快照、执行区失败与模型约定测试；变异恢复后的源码与此基线一致。行动日志见 [ACTIONS](ACTIONS.md)。

## 验收逐项

| 验收条件 | 实现与证据 |
| --- | --- |
| 全局使用生成配置、忽略系统配置、保留仓库配置 | Run 与终端探针读取 GIT_CONFIG_GLOBAL/NOSYSTEM、用合成系统配置验证它不生效、读回仓库 local.marker；mutation-baseline |
| 身份一致、空 helper、无 hooksPath/fsmonitor、登记目录 safe.directory | 探针实际运行 git config --global --list，逐项与允许集合比较；含转义身份、相对 include、XDG→Global 优先级与回退 |
| 读取账户配置不运行 git | supervisor/git_environment.rs 的 global 仅调用 git2 Config::new/add_file，所有配置生成均走此模块；git-features.txt 固定 vendored libgit2 且无 HTTPS/SSH。真实 git 仅在测试的执行边界内读回结果与提交 |
| Run 提交作者正确且真实账户目录不可读 | git_environment_run_commits_as_the_user_without_exposing_private_configuration：同一脚本提交并读回作者，两个已存在的合成私有文件均被 Seatbelt 拒绝 |
| 终端使用同一配置契约 | git_environment_terminal_uses_the_same_minimum_without_inventing_missing_identity；两个并存终端另证明新授权不改写旧配置 |
| 实际系统指示带 Task 范围 Git 约定 | ordinary_runs_send_the_task_scoped_git_convention_to_the_model：读取假上游实际收到的 Responses system/developer 消息；P2 场景 15 |
| 缺姓名／邮箱时不编造 | 终端覆盖 name-only、email-only、两者皆缺，真实全局配置读回只含存在的身份项 |

额外失败路径：全局配置不可读、语法无效、身份不是 UTF-8，以及执行目录不可写均拒绝命令；没有降级成任意身份或无边界执行。测试只用临时数据区与合成账户／凭证，未调用真实 Provider、未启动默认数据区 App、未做原生 UI 验收。

## 变异范围与结论

实际 mutator 运行 `supervisor/git_environment.rs` 的三个支持站点，单 worker、三倍超时、`--no-coverage` 明确选中全部站点；原始 `mutator.txt`、`mutator-metrics/` 保留工具原判定。copy_identity 的 NotFound 判断变异为 KILLED；global 的两个 force 标志为 SURVIVED，下面单独证明等价，不改写工具原始分类。

`force` 只移除同层已经存在的 backend（固定 libgit2 1.9.7 的 config.c::git_config__add_instance）；global 从空 Config 开始，XDG 与 Global 层各只添加一次，因此两个站点都没有可移除对象，true/false 在所有本函数输入上等价。源码摘录与完整源文件 hash：`libgit2-force-semantics.c.txt`、`libgit2-force-source.sha256`。

mutator 在 prepare/generate/write、SupervisorHub::authorize/probe/prepare_probe、RunManager::effective、Terminals::prepare 的变更代码中没有支持站点；这些改动主要是函数调用、Result 传播、字符串键值与数据构造。SYSTEM_PROMPT 的字符串内容也不属于工具的算子站点。按公开接缝回放以下行为变异，弥补这些工具范围；不把站点数量或工具的 uncovered=0 当作覆盖率。

| 回放名称 | 独立失效方式 | 结论与比较报告 |
| --- | --- | --- |
| identity-email | 账户邮箱没有复制 | KILLED；compare-identity-email.json |
| credential-helper | 没有显式空凭证助手 | KILLED；compare-credential-helper.json |
| safe-directory | 已登记 Workspace 缺 safe.directory | KILLED；compare-safe-directory.json |
| global-hook-leak | 用户全局 hooksPath 泄入边界配置 | KILLED；compare-global-hook-leak.json |
| system-config | GIT_CONFIG_NOSYSTEM 被关闭 | KILLED；compare-system-config.json |
| global-config-path | 命令指向替代 home 的不存在配置 | KILLED；compare-global-config-path.json |
| prompt-convention | 实际模型系统消息缺 Git 约定 | KILLED；compare-prompt-convention.json |
| invalid-identity | 非 UTF-8 身份被误当作缺项而继续执行 | KILLED；compare-invalid-identity.json |
| xdg-source | 全局配置需要回退的 XDG 身份丢失 | KILLED；compare-xdg-source.json |
| global-source | 高优先级 .gitconfig 身份被丢弃 | KILLED；compare-global-source.json |
| missing-identity-branch | NotFound 判断反转；真实错误被忽略、缺项被拒绝 | KILLED；compare-missing-identity-branch.json |

每个 KILLED 都有同参数、同环境的有效通过基线、实际失败用例、归属明确的失败诊断、声明源差异和 check:evidence compare 报告。源文件逐项恢复并 touch，最后与 mutation-baseline 的全部 inputs 哈希核对一致。

## 检查与交回

dryer 在四份相关产品源中未发现 ≥0.8 重复候选。crapper 计入的全部 23 个变更函数（含外置测试／夹具）均 <10，最高为 Terminals::prepare 的 9.19；[逐函数清单及范围说明](METRICS.md)。原始覆盖率 profile、合并 profdata 与仪器化测试二进制均已复制到外部证据的 coverage-raw/，不依赖待删工作树。

有效 GREEN：mutation-baseline 为 8/8；coverage-shell 是受环境列表变更影响的既有真实 shell 用例，1/1；coverage-green-corrected 的 5/5 测试通过但导出失败，补导出的 coverage-report PASS，失败原件保留。

产品提交钩子的完整 `pnpm check` PASS（`product-commit-1/result.json`、stdout.txt、stderr.txt）：协议一致性、格式、文档、类型、Rust lint 与测试全部通过；Rust workspace 1137 passed / 0 failed / 26 ignored，其中宿主 1005 / 0 / 22；desktop 431、gateway 48、scripts fixtures 145 全通过。没有为收尾再重复同一完整检查。

持久证据的 SHA-256 索引见 [ARTIFACTS.sha256](ARTIFACTS.sha256)，根目录为 `/Users/nineofour/Durio-artifacts/p2-git-86/87/`。无大二进制入 Git；运行时、构建缓存可以在 merger 核对工作树干净且无占用后随本票工作树删除，原始覆盖率与 mutator 产物已有持久副本。

剩余工作：merger 按 SESSION 把最新集成分支并入本票，解决可能的 Cargo.toml/Cargo.lock 重叠并运行受影响检查，再并入 int/p2-git-86；符合条件后由 merger 技术关闭票 87、更新共享 README/SYNC。父票 86、P2 场景表与其他票未被本实现者改动。
