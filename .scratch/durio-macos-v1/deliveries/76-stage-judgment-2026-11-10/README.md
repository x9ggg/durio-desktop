# 76 阶段判定：47 的 18 行在候选 048ea270 上的逐行绑定（2026-11-10）

执行者：Claude Code（Fable 5.1）协调者，只读判定。用户 2026-11-10 裁定「都按你建议」：不为复审小项重开候选，在 048ea270 上以绑定复用加两轮原生复核逐行判定 18 行；47 正文与 18 行定义不改；47／76 的接受与关闭仍交用户。未运行新的测试、构建或原生操作；未推送、未写 GitHub。

## 对象

| 项 | 值 |
| --- | --- |
| 候选 | `048ea2708b913467293d3b181661e5ebb7eb88bb`，tree `69d5ffa9` |
| 签名 A | `~/Durio-artifacts/2026-11-10/final-048ea270/signed/a/durio.app`，外层 CDHash `e98400f4…`，Apple Development `97D3EFB6…`，Team `4WSZ5T33CY`，`codesign --verify --deep --strict` exit 0（本次重新核对） |
| 签名 B | 同目录 `b/`，CDHash `77fd8675…`，verify exit 0 |
| 自动检查 | `pnpm check` exit 0：Rust 1128／0／26 ignored，desktop 426，gateway 48，scripts 142（[回执](../final-048ea270-2026-11-10/01-ordinary-hook/)） |
| INT | `codex/p1-remaining` `1ee2fa12`，clean；`048ea270..1ee2fa12` 非 `.scratch/` 差异为空 |

## 复用依据

76 的完整 S1–S14 跑在候选 `9c8d8c95`（签名 A `5dfe72ac…`）上，S6 失败。之后产品只改了五处，每处都在后续候选的签名 A 上原生复核：

| 产品差异 | 文件 | 复核候选与结果 |
| --- | --- | --- |
| S6 命令匹配与摘要 | `verification/plan.rs`、`judge.rs` 及测试 | 60014fae：S6 通过（[native-60014fae §2](../native-60014fae-2026-11-10/README.md)） |
| R5 断网提示 | `runView.ts`、`store/runs.rs`（`RunSummary.last_attempt_unreachable`，查询推导无迁移）、协议类型 | 60014fae：R5 通过（同上「R5 判定」） |
| 等宽字体 ` --` 粘连 | `styles.css`（Geist Mono 关闭 `liga`） | 60014fae：五个表面通过（同上 §3） |
| 计划行显示失效证据 | `verificationView.ts` | 048ea270：通过（[native-048ea270 §1](../native-048ea270-2026-11-10/README.md)） |
| 审阅卡与批次头一字一行 | `ReviewPanel.tsx` | 048ea270：1100／460／400 通过（同上 §2） |

`9c8d8c95..048ea270` 的产品差异只有上述 18 个文件（含测试）；`60014fae..048ea270` 只有 3 个前端文件。其余 S 步骤、K2／T1、64 步骤 1–8、R8 所依赖的代码在三候选间字节不变，按 [testing.md](../../../../docs/agents/testing.md) 的复用规则绑定复用。没有在 048ea270 上做单次端到端整跑。

## 18 行判定

结果只用通过／失败／未验证／不适用。证据路径均在 `.scratch/durio-macos-v1/deliveries/`。

| # | 行 | 结果 | 绑定的证据 |
| --- | --- | --- | --- |
| 1 | 跨模块 1：空目录到真实运行 | 通过 | S1–S5、S7–S13：76-final（9c8d8c95 A，Workspace 76-ws-final，主样本 MR 27／27，首个失败为上游 520 后同 Task 续作）；S6：native-60014fae（第 2 轮 Pi 逐字运行 `npm run test`／`npm run build`，VerifyReport test vitest 16／0／0、build 通过）；S10／S11 的审阅卡与计划行在 048ea270 复核 |
| 2 | 跨模块 2：批准／拒绝／取消／过时审批 | 通过 | 自动：57、58、59 closed，pnpm check 048ea270；真实 listen 审批批准一次（76-final S7）；keep 审批随 Run 停止 stale（76-run） |
| 3 | 跨模块 3：安装失败、工具缺失、模型 4xx／5xx、断网 | 通过 | 自动：54、55、70；上游 520 记首个失败且不重试（76-final）；断网手动：native-60014fae R5（1 MR／3 Attempt 全部 upstreamUnreachable，间隔 1.220／4.707 s，卡片为纯文本提示、Trace 保留 dns 原文，恢复后无续发） |
| 4 | 跨模块 4：开发服务器退出、端口占用 | 通过 | 自动：65；S7 listen 5173 就绪并随 Run 收束，S13 退出时终端 dev server 被协调停止、端口释放（76-final） |
| 5 | 跨模块 5：保存历史与追踪查询（缺失不是 0） | 通过 | 自动：71；S12 参考费用「未知」不计 0、结果率分母 0，S13 重开后历史可查（76-final）；R5 的 Trace 逐 Attempt 原文（60014fae） |
| 6 | 跨模块 6：Gateway 崩溃、强杀后重启 | 通过 | 自动：72；R8 `kill -9` 后约 2 s 自动拉起、⌘Q 后重开核对计数不变（76-final，降级态过短未观察）；无锁启动诊断 D2 与隔离降级 D1 在 048ea270 Tier A 通过（native-048ea270 §3c） |
| 7 | 责任 1：工作台 P1 能力（票 22） | 通过 | 自动：50、51、52；S3、S9（76-final）；另存为／文件路径原样（64 步骤 1–8）；mono-dash 五表面（60014fae）；TCC 手动：t1-appledev A′／B′ 与 76-final K2／T1 复核均 PASS。限制：系统「打开文件夹」面板的完整选择流程只有 49 开发构建实机记录与 Tier A 上用户「可以正常点」的观察，未在 Tier A 单独记录；同一面板服务的保存面板在 048ea270 完整走通（native-048ea270 §3a） |
| 8 | 责任 2：任务控制交互（票 20） | 通过 | 自动：58、59、66、73；S10／S11（76-final）；审阅卡三宽度与计划行当前判断（048ea270） |
| 9 | 责任 3：非 Git 文件保护与回退（票 09） | 通过 | 自动：53、62、63；S10 拒绝即恢复、S11 冲突暂缓并只恢复无冲突 24 项、恢复后不继承旧验证（76-final）；「归属不确定」「不在 Agent 写入范围」两标签原生（62-labels，真实 Pi）；ReviewPanel 改动在 048ea270 复核 |
| 10 | 责任 4：执行生命周期 P1（票 10） | 通过 | 自动：58、59、64、65、66、73；S13 ⌘Q 协调退出 `forced:false`、双击重开（76-final）；048ea270 轮旧 A ⌘Q 确认退出 `forced:false`、降级实例 D1 自然退出（native-048ea270） |
| 11 | 责任 5：Trace 与用量 P1（票 11） | 通过 | 自动：71、75；S12 请求原文脱敏、响应流、逐次 usage（76-final）；S14 凭证值按值计数 8 处 0（9c8d8c95 轮数据区）；048ea270 诊断导出模式扫描 0 命中 |
| 12 | 责任 6：Verification P1（票 12） | 通过 | 自动：67、68；S6（60014fae）；命令调整后证据失效显示（60014fae m5）；计划行与判断同源、被排除条目「未判断」（048ea270 §1） |
| 13 | 责任 7：模型服务单路径（票 15） | 通过 | 自动：69、70、75；设置修订 1 与命名凭证引用；K1 合成 A／B；K2 Keychain A 建 B 读无提示；上游 520 不重试；R5 退避 1.2／4.7 s 维持票 15（用户裁定） |
| 14 | 责任 8：权限与安全（票 08） | 通过 | 自动：54、55、57、59、61；S4 审批与 Seatbelt 边界可见、S7 listen 审批（76-final）；S14 8 处 0；隔离自检 ✓（048ea270 启动） |
| 15 | 责任 9：Agent Gateway（票 07） | 通过 | 自动：56、61；全部真实请求经中继（76-final S12）；R8 拉起后计数不变 |
| 16 | 责任 10：持久化 P1（票 19） | 通过 | 自动：56、72；R7 v33 分叉→v40 迁移与备份回读（r7-r2）；S14 凭证无明文；048ea270 沿用 v40 无需迁移 |
| 17 | 责任 11：部署 Tier A（票 21） | 通过 | 自动：74 `stage.ts --verify`；双击 S1（9c8d8c95 A）、五步启动、二次 `open -a` 转交（60014fae 首次使用、048ea270 ws-card）、关窗／退出 S13、Gateway 强杀 R8、`.dev` 数据区独立；Apple Development 重建后 Keychain／TCC 不重弹（k2-appledev、t1-appledev、76-final 复核；048ea270 A 凭证「可用」无提示、SecurityAgent 0 命中）；诊断导出、隔离降级、无锁诊断（048ea270 §3）。按 ADR 0003 2026-11-09 修订，签名身份为 Apple Development |
| 18 | 责任 12：隔离（票 25） | 通过 | 自动：55、61（L2 套件随 pnpm check）；隔离自检 ✓ 与 Seatbelt 边界（76-final S4）；隔离控制入口失败→降级且不退回无边界（048ea270 D1） |

## 阶段结论与限制

- 18 行均通过。按 [docs/acceptance/README.md](../../../../docs/acceptance/README.md) 规则，门槛行无非通过项，P1 阶段清单的技术判定为通过。用户接受、47／76 关闭与远端发布另行处理。
- 限制 1：没有在 048ea270 上做一次端到端整跑；结论依赖「未变代码复用＋变更面复核」的绑定。
- 限制 2：第 7 行系统「打开文件夹」面板的完整选择流程未在 Tier A 单独记录（见该行备注）。候选 A 仍在运行，用户可随时亲手补一次。
- 限制 3：S14 按值计数绑定 9c8d8c95 轮的数据区与证据目录；之后两轮的脱敏代码未变，048ea270 只做了导出的模式扫描。
- 复审发现的处置见 [review-048ea270-20261110](../p1-coordinator/review-048ea270-20261110/README.md)。
