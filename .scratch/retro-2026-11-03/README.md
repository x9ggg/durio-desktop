# retro 1–4 环境维护记录

日期：2026-11-03。用户在复盘后授权「1-4全都优化了」。基线为 `ea2f5b476cbb3ca5d4707e85a0babd9bfc46528b`，本轮未提交、未推送、未写 GitHub。P1 的拟 48–76 子票仍是待确认草案，没有发布或实施。

## 已交付

1. `scripts/agent-checks/evidence.mjs`：参数数组执行、输入前后哈希、Git 身份、超时／信号、原始输出与不可覆盖回执；精确测试命中与分类；变异比较绑定失败用例的诊断，不采信外部工具标签。
2. `RelayGapProbe`：复用握手闸门、命令 PID 与真实 HTTP 中继失败入口，覆盖派发前／派发后及缺口落库失败；新增派发后自然 exit 5 的验证。只修改测试，不修改产品运行时代码。
3. `documents.mjs` 与本地 pre-commit：显式检查受维护 Markdown，输出实际文件列表，保留原始归档；检查暂存文本及配置，纯文档不跑产品测试，代码变更运行 `pnpm check`。实际启用 `core.hooksPath=.githooks`，原值未设置；未覆盖其他 hook。
4. README 当前状态缩为阶段、候选、授权、下一步和原始证据链接；新增有界 `thread:summary` 投影，更新用户级 `retro` 及引用。一次实际 MCP 回读输出 655 字符，保留精确 cursor；这只是输出大小观察，不是耗时或成本 A/B。

使用入口：[检查约定](../../docs/agents/testing.md)。用户级技能路径为 `/Users/nineofour/.agents/skills/retro/SKILL.md`，新增 `references/thread-reading.md`；名称、描述与手动调用元数据未变。

## 检查与复核

| 记录                                                       | 结果与适用范围                                                                                                                              |
| ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| [full-check/receipt.json](full-check/receipt.json)         | `pnpm check` exit 0，227 项通过：宿主 130、平台 7、协议 3、监督器 6、UI 26、Gateway 24、脚本夹具 31。原始 stdout／stderr 与输入哈希在同目录 |
| [relay-contract/receipt.json](relay-contract/receipt.json) | 真实中继入口定向检查通过，6 个指定生命周期用例全部命中；只用假上游与合成凭证                                                                |
| [final-tools/receipt.json](final-tools/receipt.json)       | 复核修复后的全部脚本夹具 36 项通过，exit 0；当前脚本候选绑定于此回执                                                                        |
| [reviews.md](reviews.md)                                   | 首轮两个 P2、第二轮同源配置导入缺口均保留；r3 两路复核确认闭合，无当前剩余发现                                                              |
| [review-candidate-r3.json](review-candidate-r3.json)       | 18 文件复核清单；此前 r1／r2 清单保留。收尾只更新当前状态与本记录，工具／测试源码未再改变                                                   |
| [before/manifest.json](before/manifest.json)               | 开始前的未提交文档、被修改文件及技能备份哈希。票 47 与实现交接相对这些副本仅为 Prettier 格式修正                                            |

最后的代码变化仅涉及检查脚本；按影响复验全部脚本夹具及格式／文档检查，复用未变的 Rust、协议、UI 与 Gateway 结果，没有机械重跑全套。组合适用证据覆盖 232 项；不把它表述为同一次最终全量运行。闭合记录与收尾文档另做格式、差异、链接和哈希核对。

## 原始失败与证据边界

- 证据工具初次测试有两项失败：Node 测试 worker 的 `NODE_TEST_CONTEXT` 被子进程继承，子测试被静默跳过。运行器原本正确拒绝空命中，随后清除该内部变量；[归档失败](evidence-tools-red/receipt.json)与[修复结果](evidence-tools-green/receipt.json)保留。最初直接工具输出未另存，归档的是同一代码随后一次明确失败，不冒充第一次运行。
- [review-fixes-red](review-fixes-red/receipt.json) 保存两个真实回归失败：其他通过测试的打印导致错误 KILLED，以及未暂存格式配置掩盖暂存文档。后续 [review-fixes-green](review-fixes-green/receipt.json) 与最终脚本检查通过。
- [config-import-red](config-import-red/receipt.json) 保存 JS 配置导入未暂存依赖的同源反例；修复后限定暂存检查使用自包含 JSON、拒绝转引／插件。[定向输出](config-import-green.txt)及最终脚本检查通过。[最后探针](review-r3-probe-summary.json)确认原反例被拒且索引不变。
- 首轮／第二轮独立探针保存为 [r1 原始归档](review-r1-spec-probe.tar.gz)、[r2 原始归档](review-r2-import-probe.tar.gz)；打包后逐文件验证字节，再移除本轮创建的散置副本，避免仓库中嵌入测试 `.git`。原始临时探针未改动。
- P0 各交付目录、原始截图／日志／回执与已接受结论未变。本轮没有启动应用、调用真实模型、读取凭证、重跑旧真实验收；新工具不追认历史 TDD 或已缺失证据。

## 限制与恢复

变异匹配只支持 Node TAP 的失败 `error` 与 Rust 默认捕获的命名 panic；`--nocapture` 的交错 stderr 不作为变异诊断归属。输入清单及非秘密环境说明须由调用者覆盖实际依赖；记录不是对任意未列输入或环境变化的证明。

暂存文档接受 `.prettierrc.json`、JSON `.prettierrc` 和 `package.json` 的自包含对象，拒绝 JS／转引配置及插件；当前仓库配置受支持。没有配置时采用 Prettier 默认值。普通工作区格式化不受该限制。

回退本轮 hook 设置：`git config --local --unset core.hooksPath`。技能原文保存在 `before/retro-SKILL.md`；恢复前先核对当前文件是否仍为本轮版本，保留后续用户修改。回退工具源码按本轮文件差异处理，不覆盖开始前的 P1 规格工作。
