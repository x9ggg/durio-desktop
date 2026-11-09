# K2 重跑：Apple Development 身份（带 Team ID）签 A′/B′（2026-11-09）

## 结论

**PASS：B′ 读取 A′ 建立的钥匙串条目时没有弹出任何提示，Team ID 假设成立。** 上一轮 K2 的失败原因是签名没有 Team ID（Durio Dev 自签证书，`TeamIdentifier=not set`）。重建产物 cdhash 不同，于是被当成另一个应用，重新弹出提示。这次换成带 Team ID 的身份，同样是 cdhash 不同的重建产物 B′，读取时不再弹提示。

- **授权**：用户选择「先用 Apple Development 试一轮（推荐）」。本轮只用登录钥匙串里现有的身份给临时副本签名，然后重跑 K2。没有改产品代码和 ADR，没有新建证书，没有改信任设置，也没有执行 R7、R2、R1。
- **默认数据区**：只做了 `stat` 前后对比，87 项完全一致（`default-area-*.txt`）。
- **真实模型请求**：0 次，只向假上游 `127.0.0.1:59135` 发了 2 次请求。

## 身份（[identity-select.txt](identity-select.txt)）

| 指纹 | Team ID（OU） | 到期 | 选用 |
| --- | --- | --- | --- |
| `76AB2DB76BB8E242039528688F64EB786EA3376D`（752803179@qq.com） | `ND68ZVJ4T7` | 2027-04-15 | 否 |
| `97D3EFB6F2741CE2124928DD9DF16FD00071FA23`（tzp960806@outlook.com） | `4WSZ5T33CY` | 2027-08-10 | **是**，到期较晚 |

两个身份都有效。读取 Team ID 和到期时间时只把公钥证书交给 openssl 解析，没有接触私钥。

## 输入与签名

- **未签名冻结件来源**：`~/Documents/.../r3-ccd84d80/{a,b}/durio.app.frozen-unsigned` 处于 iCloud dataless 状态（`compressed,dataless`）。用 ditto 复制时卡在下载上，我停掉了这次复制，删除了复制了一半的目录，没有动原件。改用 R3 留在本地、未同步的冻结件 `/private/tmp/r3{a,b}/a/durio.app.frozen-unsigned`，用 `ditto --noextattr --noqtn` 复制到 `/private/tmp/k2ad/{a,b}/`。
- **复制后的核对**：按 R3 绑定文件逐个比对 SHA。`a-binding.json` 为 `fc03e6b2…2d85`，`b-binding.json` 为 `5e0cfcfc…cd6d`，与 R3 记录一致。A、B 的 204 个文件全部一致，1 个符号链接也一致（[copy-verify-a.json](copy-verify-a.json)、[copy-verify-b.json](copy-verify-b.json)）。
- **签名**：[sign.sh](sign.sh) 复制自 R3，只把签名身份换成 `97D3EFB6…`。仍然从内到外签名：Pi `.node`、supervisor、Node（`--identifier app.durio.desktop.dev.node`，entitlements 用 `node.plist`）、外层 `.app`（`host.plist`）。不加 hardened runtime，参数为 `--timestamp=none`，不签 Codex。entitlements 的 SHA 与 ccd84d80 源码一致（`55a9c3db…`／`b43515a8…`）。签名时没有出现钥匙串提示，90 秒看门狗也没有触发。
- **哈希对应**：用 R3 的 [record.py](../r3-signing-2026-11-09/record.py) 生成 `signed-{a,b}/record.json`。200 个文件不变，4 个已签 Mach-O 改变，新增 1 个 `CodeResources`，结果为 `explained=true`。`verify --deep --strict` 的 exit 为 0。

| 对象 | A′ CDHash | B′ CDHash |
| --- | --- | --- |
| 外层 `.app`（`app.durio.desktop.dev`） | `bec636f2375a8b3fa6b0d369831b0a233a799ffa` | `70165cdf07ea673bc49859590a6644b5731fc475` |
| Pi `.node` / supervisor / Node | `f40f105e…` / `c78815b3…` / `ba4878b6…` | 同左 |

所有自签对象的 `TeamIdentifier` 都是 `4WSZ5T33CY`，见 [inner-summary.txt](inner-summary.txt)。外层 DR 原文如下，A′ 和 B′ 相同：

```
identifier "app.durio.desktop.dev" and anchor apple generic and certificate leaf[subject.CN] = "Apple Development: tzp960806@outlook.com (5KXW2QU399)" and certificate 1[field.1.2.840.113635.100.6.2.1] /* exists */
```

**与预期不同**：DR 原文里没有直接出现 Team ID，也就是没有 `subject.OU` 子句。Xcode 给 Apple Development 生成的默认 DR 以 Apple 锚点、叶证书 CN 和 WWDR 中间证书标记来约束。Team ID 体现在签名的 `TeamIdentifier` 字段里，钥匙串 partition list 依据的是这个字段，而不是 DR。A′ 和 B′ 能互相满足对方的 DR，见 [cross-dr.txt](cross-dr.txt)。

## K2（service `app.durio.desktop.dev.model-service`，account `durio-acceptance-k2b`，值为合成值）

| 步 | 结果 | 证据 |
| --- | --- | --- |
| 1 前置 | 查询该 account 返回 44；不带 account 只按 service 查询也返回 44，说明不存在同名条目。PASS | `keychain/precheck.*` |
| 2 A′（pid 19074，HOME `/private/tmp/dk2b-172007/home`） | 数据区落在隔离 HOME 内。保存设置修订 1 后，凭证显示「可用」，**没有提示**。条目 `cdat` 为 `20261109092214Z`，晚于前置查询时间。先发现并登记 Node 和 npm 工具链，之后才显示「可派发」。发送 `Check durio-fake:echo-key-stream`，返回 `echo Bearer [REDACTED]`。假上游记录 09:24:07Z 有 1 次请求，`authOk: true`。之后按 ⌘Q →「确认退出并停止活动」正常退出。PASS | `shots/k2-a-0*.png`、`keychain/created.*`、`fake-upstream-requests-after-A.txt` |
| 3 B′（pid 20956，使用同一 HOME） | 启动前复核 cdhash 为 `70165cdf…`。启动后凭证直接显示「可用」，**没有任何钥匙串提示**。发送同一句话后闭环完成，假上游记录 09:26:00Z 有第 2 次请求，`authOk: true`。之后正常退出。PASS | `shots/k2-b-0*.png`、`fake-upstream-requests-after-B.txt`、`securityagent-watch.txt` |
| 4 清理 | `delete-generic-password` 返回 0；精确回验返回 44，stderr 为规定文本。PASS | `keychain/delete.*`、`keychain/postcheck.*` |

- **提示监视**：从 B′ 启动前到退出后（09:25:06Z–09:26:19Z），后台每 0.5 秒用 `pgrep -x SecurityAgent` 检查一次，一次都没有命中。`securityagent-watch.txt` 为空，表示没有命中。A′ 运行期间做了几次单点检查，也都没有发现。
- **与上一轮的差异**：两轮的条件相同，都是重建产物、cdhash 不同、旧式文件钥匙串 `login.keychain-db`、产品写入时不带自定义 ACL。唯一的变量是签名有没有 Team ID：上一轮是 `not set`，这一轮是 `4WSZ5T33CY`。上一轮 B 一启动就弹出 SecurityAgent，这一轮 B′ 没有弹。这与推断一致：有 Team ID 时，partition list 按 `teamid:` 匹配，而不是按 `cdhash:` 匹配。我没有读取 ACL 或 partition list 来直接证实这一点，因为那需要 dump 或输入密码，不在本单范围内。
- **进程**：两个 App 都通过产品自己的退出流程结束，没有向它们发送任何信号。假上游是本会话启动的后台任务，已用 TaskStop 停止。
- **脱敏**：在本目录、临时 HOME 和 project 中 grep 合成值，没有命中（`redaction.txt`）。合成值文件已用 `rm -P` 删除，临时目录 `/private/tmp/dk2b-172007` 也已删除。

## 遗留

- 已签的 A′、B′ 留在 `/private/tmp/k2ad/{a,b}/durio.app`，重启后会消失，未签名副本在同一目录下。它们只用来验证假设，不是交付产物。
- 本轮只说明「带 Team ID 的身份可以消除重建后的重弹」。用哪个身份作为 Tier A 的产品签名，是否修改 ADR 和票 74/21，都需要协调者另行裁定。
