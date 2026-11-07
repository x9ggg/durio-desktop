# 69／70 凭证用途与设置提交整合（2026-11-08）

旧 Run 的首发和重试按冻结的上游地址核对凭证用途，在登记 Attempt 前拒绝错配。同名凭证的设置核对、凭证写入、SQLite 提交和发送登记有序。设置最终提交继续拒绝宿主已知秘密出现在非秘密字段。两票保持 open，等待受影响的独立 Spec／Standards 复审。[来源结果](../../deliveries/69-70-credential-purpose-2026-11-08/original/RESULT.md)

## 用途与兼容边界

- 版本化记录在原 Keychain service/account 的同一项中保存规范化 Base URL、Responses／Bearer 和秘密。等价 URL 与同用途轮换可继续使用，已登记的 Attempt 按当时材料及版本收尾。跨用途仅写凭证、设置事务失败后，重开仍拒绝旧配置，显式保存匹配用途的设置可恢复。
- 旧纯 token 只沿同名引用最近的持久地址兼容。旧格式无法追溯修复前的跨用途部分写入。用途记录也无法识别账户或上游授权范围的变化。新格式由支持版本化记录的宿主读取。设置提交核对新值、当前可读旧值和此前已解析的值，宿主设置、派发与诊断共享 `KnownSecrets`。
- P0 环境接缝按来源当时提供的端点复核。M1–40 原位原文保留，服务身份、IPC 和 Provider 协议沿用既有契约，`PROTOCOL_VERSION` 为 11。

## 固定来源与合并

- INT 起点为 `codex/p1-remaining` 的 `6d8f9a1adbe089bcd8b172245ecfce961f8cce38`，tree `def438f586324b94b07b4553fc5ec9e2c49128d0`。来源 `codex/p1-repair70-credential-purpose` 的干净 tip 为 `c1d5e72dc4866004564d4f6d440acc72ffa1acfd`，tree `745a80d0c41961f62b3aa79c276ccdd3b296c850`，直接父 `639afe5b07e31dddffb5687cd3f69973a3952ee6`。父提交到 INT 只有八个 51 整合档案路径变化。来源提交改动 12 个 Rust 路径。普通产品门槛实测的完整来源树包含 51 修复。
- 从来源建稀疏整合树，将固定 INT 合入，保留来源和 INT 的祖先关系。合并提交只改变 `.scratch/`，使用仓库普通 docs-only hook，然后向 INT 快进。产品文件 blob 与模式和 `c1d5e72d` 一致，来源产品门槛按实测输入复用。[静态审计](../../deliveries/69-70-credential-purpose-2026-11-08/static-audit.json) · [重放核对](../../deliveries/69-70-credential-purpose-2026-11-08/original/replay-verification.txt)

整合首轮静态审计将随包 Node 路径当作 Git blob，Git 返回路径不在提交内。随后按来源中的固定运行时实体核对 SHA-256。整合新写文本通过差异空白检查。全量暂存差异有 63 处原始档案空白诊断，留在 `/private/tmp/durio-p1-merge70-private-20261108-tuwg0ahf/complete-staged-whitespace.txt`。补丁及测试输出按原字节保留。

## 复用的检查与原件

- `dc1c5ec7` 加测试补丁的五项实际业务 RED 均在测试断言处失败。首个合成 HTTPS 上游实际收到第二端点的 Bearer。凭证写入后的 SQLite 故障让重开旧配置仍可发送，旧 Run 返回 200 且第一端点收一次。并发无新值保存、轮换时旧秘密进入设置及旧纯 token 跨用途复用各命中一项失败。按补丁重建的 204 个输入与回执前后快照逐项相符。[RED 回执](../../deliveries/69-70-credential-purpose-2026-11-08/original/01-red/receipt.json) · [原始输出](../../deliveries/69-70-credential-purpose-2026-11-08/original/01-red/stdout.txt) · [测试补丁](../../deliveries/69-70-credential-purpose-2026-11-08/original/red-test-only.patch)
- 来源普通 hook 的 `pnpm check` 通过。Rust 1081 通过、0 失败、26 ignored，其中桌面 949 通过、0 失败、22 ignored。Desktop／Gateway／脚本 Node 418／48／135 通过。上述五项、同用途轮换、已登记收尾和真实 Pi 冻结回归在同轮通过。[原始 hook](../../deliveries/69-70-credential-purpose-2026-11-08/original/ordinary-hook.stderr.txt) · [二进制与链接绑定](../../deliveries/69-70-credential-purpose-2026-11-08/original/ordinary-hook-binding.json) · [受影响 GREEN](../../deliveries/69-70-credential-purpose-2026-11-08/original/affected-green.txt)
- 同轮 LLVM 与 V8 原件已按清单核验。变动的行为函数 CRAP 最大 8.0，`persist` 8.0、`with_current` 6.0、`decide` 7.0。`Host::start_in_account` 接入共享秘密集合，继承基线 CC 12，同轮 CRAP 12.0，仍待 74 的相关 Host 工作处理。Dryer 0.8 无候选。[CRAP 原始报告](../../deliveries/69-70-credential-purpose-2026-11-08/original/quality-crapper.txt) · [Host 基线](../../deliveries/69-70-credential-purpose-2026-11-08/original/quality-baseline-host.txt) · [Dryer](../../deliveries/69-70-credential-purpose-2026-11-08/original/quality-dryer.txt)
- 51 份原始文本按字节归档。私有目录 `/private/tmp/durio-p1-merge70-private-20261108-tuwg0ahf` 保存 RED 和 GREEN 的实际桌面测试二进制及各自 Platform／Protocol extern、8 份 LLVM profraw、1 份合并 profdata、129 份 V8 原件与暂存 WIP 的完整树清单。两份构建身份与覆盖原件的哈希均核对过，原实现证据目录保持原状。[文本清单](../../deliveries/69-70-credential-purpose-2026-11-08/archive.sha256) · [私有实体与 SHA-256](../../deliveries/69-70-credential-purpose-2026-11-08/private-assets.sha256) · [原实施日志](../../deliveries/69-70-credential-purpose-2026-11-08/original/LOG.md)

RED 使用本机假上游、测试客户端专用临时 CA、内存 CredentialStore 和隔离 SQLite。真实 Keychain、真实 Provider、签名、TCC 与默认数据在本轮未经操作。最终原生 App 处于构建前准备。旧真实验收按各自候选保留。[票 69](../../issues/69-model-settings-keychain.md) · [票 70](../../issues/70-model-send-policy.md) · [当前队列](../../deliveries/p1-coordinator/CURRENT.md)
