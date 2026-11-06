# 54 合并树复核（2026-11-06）

票分支输入 `250f1f2c3e902bb5571221b602f7dbabfba5df35`，集成输入 `0739be73e6ad2529ddca60a852e1d3b84aa316ff`。在票树执行 `git merge --no-ff --no-commit codex/p1-remaining`，无冲突；正常 hook 通过后得到合并提交 `c37eb8bc1893f4889cc99cedd4a23e051c408c2a`。本票相对集成输入的唯一产品侧差异仍为 `toolchain/tests.rs` 的补覆盖，生产实现无新改动，新增迁移 0、协议变化 0。主题 README／SYNC 与他票记录均逐字保留集成版本。

## 输入与接口适用性

[input-applicability.json](input-applicability.json) 记录冻结候选 `1d17fb81`、票输入、集成输入及合并树的 SHA-256：`toolchain.rs`、`store/toolchain.rs` 整份相同；`macos.rs` 中 `account_field/account_path` 及缓冲分配、错误与空指针门控相同。59 修改了其他平台进程查询与等待代码，未修改账户字段契约；不把整份 macos.rs 声称为冻结输入。

账户合成单元测试只传入 None、空指针和有效 NUL 结尾字符串；账户集成测试以 `id/dscl` 为对照读取字段，不启动真实登录 shell。Toolchain 用例沿用合成安装树、应用数据、Keychains 目录与假 shell。取消发现补测在合并后的 `running_process` 接口上通过；正常 hook 也通过真实运行进程身份和退出进程的既有平台用例。宿主定向用例使用临时应用数据／缓存、未配置模型与真实监督器自检，验证 Host 构造和监督器连接，未启动原生窗口。

## 检查与历史失败

| 检查                                                 | 结果                                 | 证据                                                      |
| ---------------------------------------------------- | ------------------------------------ | --------------------------------------------------------- |
| macOS 单元测试（账户字段、PID／组／时间映射、EINTR） | 3 PASS                               | [receipt](platform-macos/receipt.json)                    |
| 平台账户对照（登录 shell、忽略 SHELL、uid）          | 3 PASS；专用 child 默认 ignored 不计 | [receipt](platform-account/receipt.json)                  |
| Toolchain 合成范围                                   | 26 PASS；危险 fork 风暴显式 skip     | [receipt](toolchain-2/receipt.json)                       |
| Host 经真实监督器启动自检                            | 1 PASS                               | [receipt](host-supervisor/receipt.json)                   |
| 正常 merge pre-commit 的完整 `pnpm check`            | exit 0                               | [原始输出](pre-commit.txt)、[合并结果](merge-result.json) |

首次 Toolchain 定向计划误加 `--lib`，而 durio-desktop 只有 binary target，产生 [COMPILE_ERROR](toolchain/receipt.json)；原始计划与诊断保留。移除该参数后另建 `toolchain-2` 记录，宿主计划亦在首次执行前修正。此为检查入口错误，不是产品测试失败，不纳入变异分类。

未重跑已适用的全套变异。两份历史 canonical 比较在合并树重新核对原始产物，仍为 [控制目录 KILLED](control-recomparison.json) 与 [取消发现 KILLED](cancel-recomparison.json)。最终 helper 对应的三份 mutator raw SHA-256 均与既有摘要一致，归属和无超时事实见 input-applicability.json 与原 sweep-repair 报告。

## 44 点最终口径与边界

冻结 44 点合并本票补覆盖后为 **41 个实际测试失败、2 个等价、1 个 INVALID**。其中两个新增有效 K 为控制资源双向包含与 future 丢弃时的单 shell 退出保护；其余代表性 canonical 比较与冻结记录沿用，不声称全部 41 点均重新运行 canonical 比较。

两个等价分别是存储错误列号 `0→1` 与账户缓冲初值 `0→1`。冻结位置 `macos.rs:623` 的空指针过滤变异仍为 **SIGSEGV INVALID**，不计 KILLED，未再施加崩溃变异。

取消用例只证明单个 shell 的 drop 保护，未证明任意后代组在取消时收束，提前 I/O 错误仍未单独注入。原票历史 TDD、原生与 Tier A 限制继续保留，State 为 open，由协调者另行验收。未使用默认应用数据、真实 Keychain、真实模型、签名或 TCC，未动 durio-probe.sh。合并检查前、hook 后的本树 PPID 1／cwd 快照均为空，未发清理信号，见 [before](orphans-before-hook.json)、[after](orphans-after-hook.json)。
