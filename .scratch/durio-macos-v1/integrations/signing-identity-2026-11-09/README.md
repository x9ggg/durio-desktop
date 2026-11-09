# Tier A 签名身份改为 Apple Development：R3／K2／T1 证据整合与 ADR 0003 修订（2026-11-09）

fresh merger 是 INT 本次唯一写入者。74 保持 open；21、32 只追加评论，状态不变。

## 身份与祖先

| 角色 | Commit | Tree |
| --- | --- | --- |
| INT 整合前 | `ccd84d80c835ad338d51fd47684688c57b7ada52` | `4db7fa4a659701a27898e4768f100097fc64efdb` |
| 证据分支 `codex/p1-r3-signing` HEAD（快进目标） | `3a2cf24264ba0742e3267d28b1e3abef97018eb7` | `086dec2f34b4f2d2d2baf6d26d56e3a7c79d1e37` |
| 产品基准 | `d347ecbae70087906297091a855185b4bebc378e` | `382949c0dbe2cc51038b4e65d8a1b58f8c09ae35` |

1. 整合前 INT 在 `codex/p1-remaining`，HEAD `ccd84d80`，工作区 clean。
2. `git merge --ff-only 3a2cf242`：无合并提交、无冲突。`ccd84d80..3a2cf242` 共 4 个提交，只改 `.scratch/`：
   - `9ca66855` R3：在 `ccd84d80` 上重新冻结 A、重建 B，以 Durio Dev 签名。
   - `08020f69` K2／T1（Durio Dev）：K2 FAIL、T1 PASS、Node 冒烟 PASS。
   - `6c35bc6e` K2（Apple Development）：PASS。
   - `3a2cf242` T1（Apple Development）：PASS。

## 产品字节核对

`git -c core.quotepath=off ls-tree -r` 去掉 `.scratch/` 后，快进后的 INT HEAD 与 `d347ecba` 逐行一致：382 个路径，两侧列表 SHA-256 均为 `5dbbc1df4381f90fa9892d8ab1852cbb73bfe9c2a3f3ddb2931692fd809e750e`；`git diff --quiet d347ecba HEAD -- . ':!.scratch'` 退出 0。没有产品改动，不重跑产品 hook；上一轮复用的来源 hook（Rust 1122／0／26 ignored，desktop 421、gateway 48、scripts 142）仍然适用，见 [上一整合](../repair74-codex-layout-2026-11-09/README.md#第二次整合)。

## 证据与结论

| 交付 | 签名身份 | 结论 |
| --- | --- | --- |
| [R3 签名](../../deliveries/r3-signing-2026-11-09/README.md) | Durio Dev（SHA-1 `EFC2B5B7…`，无 Team ID） | A、B 签名完成，`verify --deep --strict` 通过，DR 互相满足 |
| [K2／T1](../../deliveries/k2-t1-2026-11-09/RESULT.md) | Durio Dev | K2 **FAIL**（重建的 B 读取 A 建的合成条目时弹出 SecurityAgent）；T1 PASS；Node 冒烟 PASS |
| [K2 重跑](../../deliveries/k2-appledev-2026-11-09/RESULT.md) | Apple Development `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`（Team `4WSZ5T33CY`，2027-08-10 到期） | K2 **PASS**（B′ 读取全程无钥匙串提示） |
| [T1 重跑](../../deliveries/t1-appledev-2026-11-09/RESULT.md) | 同上 | T1 **PASS**（A′ 首次提示由用户允许，B′ 不重弹） |

两轮 K2 的条件只差签名是否带 Team ID：支持「登录钥匙串 partition list 对无 Team ID 签名按 cdhash 记录、对有 Team ID 签名按 `teamid:` 记录」的推断；partition list 本身未直接读取（需 dump 或登录密码，不在授权范围）。TCC 按 DR 匹配，两种身份重建后都不重弹。

## 用户裁定

协调者日志第 116 步：用户选择「改用 Apple Development（推荐）」，修订 ADR 0003，Tier A 改用 `97D3EFB6…`；A′／B′ 即 R3 产物。此前第 114 步用户选择「先用 Apple Development 试一轮」授权对照实验。日志只有日期（2026-11-09），没有具体时刻，此处不补造。

## 文档改动

- [ADR 0003](../../../../docs/adr/0003-apple-silicon-only-bundled-runtime-developer-id.md)：标题「自签名开发构建」改为「本机开发构建」；增加 2026-11-09 修订注；决定改为以本机 Apple Development 身份（带 Team ID）签名；Considered Options 增加「Durio Dev（无 Team ID）」与「保留 Durio Dev 并自定 ACL／partition」两项及证据链接；Consequences 写明 partition／TCC 的匹配依据和代价（每年续签、签名带 Apple ID 标识、身份只在本机、不分发不公证）；历史追加一行，原历史保留。文件名保留 developer-id（沿用 2026-11-01 修订维持链接的做法）。
- [GLOSSARY](../../../../GLOSSARY.md)「开发构建」：定义改为 Apple Development 身份（带 Team ID）签名；自签名「Durio Dev」包列入 _Avoid_。术语表格式规则不要求保留旧义，旧义只在 ADR 0003 中保留。
- `docs/acceptance/stages/p1.md`（表后）、`p4.md`（范围段后）、`docs/handoff/implementation-start.md`（第 17 行下）只追加注记：「Durio Dev」签名按 ADR 0003 修订改为 Apple Development 身份，验收含义不变。原文不改。文档 hook 首次因 p1.md、p4.md 原有表格未按 prettier 对齐而 FAIL；按 `documents.mjs --write` 只调整表格空白与分隔线长度（去空格、折叠连字符后与改前逐行一致），文字不变。`docs/research/` 未改。

## 记账

- 票 74、21、32 的 Comments 各追加一条：身份变更、K2／T1 结果、证据指针；正文中「Durio Dev」表述以该条为准，正文不改写。三票 `Sync:`、`Updated:` 已更新；21、32 状态不变。
- 票 74 逐项：验收 5（Keychain／TCC 重建后不重弹）在 Apple Development 身份下已有 K2、T1 证据（隔离 HOME、`open -n --env HOME` 启动，不是双击）；验收 1（双击启动）、4（首次使用流程）仍需 R7 之后的 Tier A 实跑。剩余缺口：双击首启、R7 迁移观察、Go to Folder 复核。**74 保持 open。**
- [P76-PLAN](../../deliveries/p1-native-final-2026-11-09/P76-PLAN.md)「§5 状态追记」追加「追记 3」：R3 已完成（Apple Development）；K2、T1 已完成；B6／B7／B8 已由用户给出（B6＝`https://amr-link.open-design.ai/v1`，B7＝`deepseek-v4.1-flash`，B8＝`opendesign-p1`，经协调者转达，日志未记原文）；R7、R2、R1、R6、R8、R9、R5 已授权、未执行。
- `CURRENT.md`、`SYNC.md` 只追加。

## 未做与后续

- 未构建、未签名、未启动 App，未接触钥匙串或 TCC。
- 产品代码无 Durio Dev 引用（T1 重跑执行者核对），本次无产品改动。
- 登录钥匙串中的 Durio Dev 证书（SHA-1 `EFC2B5B7…`）仍在，是否删除由用户决定。
- 下一步：R7 → R2 → R1／R6／R9 → R8 → R5。P1 整体未通过。
