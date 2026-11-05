# 票 70 待授权：原生界面验收计划（合成钥匙串条目＋本机假上游）

本计划仿照票 69 的 B（`deliveries/69-model-settings-keychain/keychain-acceptance/README.md`），用来核对票 70 的设置面板：服务状态行、停用／启用／撤销授权／删除四个操作，以及停用和撤权后新的发送被拒。

**执行前必须另行取得用户授权。** 本计划只写了方案、脚本参数和合成测试：没有运行任何 `security` 命令，没有碰真实钥匙串，没有设置 `DURIO_KEYCHAIN_PROBE`，也没有启动应用。

**不在本轮范围**：
- 真实 API Key 与真实模型调用；
- 锁定登录钥匙串、修改 ACL、拒绝诊断；
- 签名重建后的稳定性（票 74）；
- 在途 Run 的后续调用在中继被拒。这一项由端到端用例证明，见票 70 Delivery record ②。

## 授权申请清单

| 项目 | 内容 |
| --- | --- |
| 候选提交 | `pinned-identities.txt` 中的「构建提交」。执行时 HEAD 须等于它，或者与它之间只有 `.scratch/` 下的文档变化：`git diff --stat <构建提交> HEAD -- . ':!.scratch'` 输出为空 |
| 钥匙串对象 | 当前用户登录钥匙串文件（`<passwd 主目录>/Library/Keychains/login.keychain-db`）中的 generic password：service `app.durio.desktop.dev.model-service`，account `durio-acceptance-70`。凭证值为合成的 `durio-synthetic-acceptance-70`。该引用名与 69 的 A（`durio-probe`）、B（`durio-acceptance-69`）以及 76 的 R2 都不重叠 |
| 钥匙串动作 | 由 debug 宿主经产品接缝新建一项，并在面板显示时读取它（不显示值）。`product-item.sh` 用 `security find-generic-password` 做前置、新建确认和事后查询，都不加 `-g`／`-w`；用 `delete-generic-password` 删除一次 |
| 其他对象 | 隔离 BASE：`/private/tmp/durio-t70-native-1`，执行前须不存在；重做时换成 `-2`、`-3`…，不复用。本机假上游 `http://127.0.0.1:47069/v1`，只监听回环，只接受该合成值 |
| 影响 | 登录钥匙串中短暂多出一项合成条目，其访问控制信任 debug 宿主。另有一个假上游进程，以及 BASE 下的隔离数据区。不读取、不改动其他条目，不连接任何真实服务 |
| 消息条数上限 | 经产品输入框至多 **3** 条：<br>1. 第 7b 步：正对照 1 条，期望假上游收到 1 个请求；<br>2. 第 8 步停用后：1 条，期望被拒；<br>3. 第 8 步撤权后：1 条，期望被拒。<br>假上游收到的请求总数上限 **1**。若授权不含正对照，跳过 7b，上限改为 2 条、0 个请求 |
| 停止条件 | 任一情况立即停止，保留现场，不重试：<br>- 固定值不符；<br>- 条目已存在（`precheck` 退出 3）；<br>- 端口被占用（假上游 `EADDRINUSE` 退出，或就绪行不是 `{"port":47069}`）；<br>- 任一步退出码非 0；<br>- 截图或状态与期望不符，或结果不明；<br>- 假上游收到超出上限的请求。<br>钥匙串授权或解锁对话框由用户本人处理，执行者不代点 |

## 固定对象

`pinned-identities.txt`（本目录）记录以下各项。执行前逐项核对：

- 构建提交；
- `target/debug/durio-desktop`、`target/debug/durio-supervisor` 的 SHA-256 与 CDHash（用 `codesign -dvvv` 查看）；
- 本计划的 SHA-256；
- `scripts/keychain-acceptance/product-item.sh`、`deliveries/50-edit-and-save/scripts/desktop-check.sh`、`scripts/fake-upstream/serve.mjs`、`scripts/fake-upstream/fake-model.mjs` 的 SHA-256。

固定之后，不得再重建 `target/debug/durio-desktop`：`desktop-check.sh seed` 只编译测试二进制，第 3 步之后要再核对一次宿主哈希。若必须重建，先重新固定，再追加记录，原文件保留。

## 证据目录与判定

- `RUN=.scratch/durio-macos-v1/deliveries/70-model-send-policy/native-acceptance/runs/N-<UTC 时间>`，先 `mkdir -p "$RUN"`。钥匙串本轮目录为 `$RUN/keychain`，由 `precheck` 创建。
- 所有 `product-item.sh` 调用都带 `DURIO_KEYCHAIN_PROBE=authorized DURIO_ACCEPTANCE_ACCOUNT=durio-acceptance-70`。`DURIO_SECURITY`、`DURIO_LOGIN_KEYCHAIN` 只供合成测试使用，执行时不得设置。脚本只接受 `durio-acceptance-69` 与 `durio-acceptance-70` 两个引用名，其他值退出 64（`scripts/keychain-acceptance/keychain-acceptance.test.mjs`）。
- 「明确不存在」、「本轮新建」与清理规则同票 69 的 B：
  - 只有退出码 44 且 stderr 为固定文本，才算明确不存在；
  - `verify-created` 要求条目在登录钥匙串文件中，且 `cdat` 不早于前置检查；
  - `delete` 只删一次，删除后须再查询为明确不存在。
- 原生操作使用 cmux-cua：每个 agent 用自己的 `session`；截图目录先 `mkdir -p`。操作前取 GUI 锁（`scratchpad/locks/gui`），结束后释放。输入框用 element_index 加 foreground 键入。消息以 `Check ` 开头，避开票 69 见到的首字母自动大写。

## 步骤

在 worktree 根目录执行。任一步不符即停止。

1. **核对固定值**：
   - HEAD 满足上表「候选提交」的条件；
   - 各 SHA-256 与 CDHash 与 `pinned-identities.txt` 一致；
   - `env | grep -E '^DURIO_(MODEL_|SECURITY|LOGIN_KEYCHAIN)'` 无输出；
   - `test ! -e /private/tmp/durio-t70-native-1`；
   - `lsof -nP -iTCP:47069 -sTCP:LISTEN` 无输出；
   - 取得 GUI 锁。
2. **前置检查**：`DURIO_KEYCHAIN_PROBE=authorized DURIO_ACCEPTANCE_ACCOUNT=durio-acceptance-70 scripts/keychain-acceptance/product-item.sh precheck "$RUN/keychain"`，须退出 0；退出 3 表示条目已存在，按停止条件处理。
3. **seed**：
   - `.scratch/durio-macos-v1/deliveries/50-edit-and-save/scripts/desktop-check.sh seed /private/tmp/durio-t70-native-1 /private/tmp/durio-t70-native-1/project`，须输出 `SEEDED`；
   - 再核对一次 `target/debug/durio-desktop` 的 SHA-256。
4. **假上游**：
   - 在独立 Terminal **前台**运行，stdin 保持为 tty（不得接 `/dev/null`）：`DURIO_FAKE_UPSTREAM_KEY=durio-synthetic-acceptance-70 DURIO_FAKE_UPSTREAM_PORT=47069 apps/desktop/sidecars/node/bin/node scripts/fake-upstream/serve.mjs > "$RUN/fake-upstream.stdout.txt" 2> "$RUN/fake-upstream.stderr.txt"`；
   - 就绪行须为 `{"port":47069}`，且确认进程仍在；
   - 进程退出即停止。
5. **保存设置**：
   - `desktop-check.sh launch /private/tmp/durio-t70-native-1`。
   - 在「模型服务」中填写：服务名称 `OpenDesign`，地址 `http://127.0.0.1:47069/v1`，model ID `fake-model`，凭证引用名 `durio-acceptance-70`，凭证 `durio-synthetic-acceptance-70`；然后保存。
   - 期望：
     - 提示「已保存设置修订 1：之后的新 Run 使用它，进行中的 Run 保持受理时的选择。」；
     - 「新 Run 此刻会选用」为「设置修订 1」，凭证「可用」，状态「启用」；
     - 有「停用」「撤销授权并停止相关 Run」「删除配置」三个按钮。
   - 截图 `05-saved.png`。
6. **确认本轮新建**：`… product-item.sh verify-created "$RUN/keychain"`，须退出 0。
7. **重开**：
   - ⌘Q 后再次 `launch`。期望设置修订 1 被选用，凭证「可用」，状态「启用」，Run 面板为「可派发」。截图 `07-reopened.png`。
   - **7b（正对照，可选）**：发送 `Check native 70 enabled` 一次。期望 Run 完成，输出 `SYNTHETIC_MODEL_REPLY`；假上游请求数为 1，且 `authOk: true`。截图 `07b-sent.png`，请求摘要按下述命令存 `requests-07b.txt`。
8. **使用状态变更**：依次点击以下按钮，每步后读回面板，并在各自文件中保存截图与请求摘要。
   1. **停用**：
      - 期望状态行为「已停用」，说明含「进行中 Run 的后续调用与重试都不发送」；提示为「已停用：没有进行中的 Run 受影响。」；按钮为「启用」「撤销授权并停止相关 Run」「删除配置」。截图 `08a-disabled.png`。
      - 在 Run 输入框输入 `Check native 70 disabled` 并发送。期望二者之一：发送按钮不可用且 readiness 为「不可派发 Run：模型服务不可用：模型服务已停用…」；或者提交被拒，并给出同一原因。
      - 期望不新增 Run，假上游请求数不变。截图 `08a-refused.png`，存 `requests-08a.txt`。
   2. **启用**：期望状态「启用」，提示「已启用：…」，Run 面板恢复「可派发」，不发送。截图 `08b-enabled.png`。
   3. **撤销授权**：
      - 期望状态行为「已撤销使用授权」，说明含「本地撤权不代表服务商已撤销凭证」；提示为「已撤销使用授权：已请求停止 0 个依赖它的进行中 Run。」；按钮为「启用」「删除配置」。截图 `08c-revoked.png`。
      - 输入 `Check native 70 revoked` 并发送。期望与停用后相同，原因为「模型服务的使用授权已撤销…」。截图 `08c-refused.png`，存 `requests-08c.txt`。
   4. **删除配置**：
      - 期望状态行为「已删除」；「新 Run 此刻会选用」为「未配置」；说明为「设置修订 1 所属的服务已删除；保存新的设置会建立另一个服务…」；提示为「已删除配置：修订与 Trace 历史保留，钥匙串中的凭证没有删除。」；没有操作按钮。
      - 若做过 7b，那个 Run 的 Trace 仍显示「选用来源：设置修订 1」与参数行。
      - 截图 `08d-deleted.png`；如有 7b，另截 `08d-history.png`。

   请求摘要只保存 URL、`authOk` 与场景，不保存请求头。命令：`curl -s http://127.0.0.1:47069/__fake/requests | apps/desktop/sidecars/node/bin/node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>console.log(JSON.stringify(JSON.parse(s).map(r=>({url:r.url,authOk:r.authOk,scenario:r.scenario})))))'`。
9. **收尾**：
   1. **退出**：⌘Q 退出 durio；在假上游终端按 Ctrl-D，退出码记入 `fake-upstream.exit.txt`；确认 47069 无监听；释放 GUI 锁。
   2. **归档**：把 `/private/tmp/durio-t70-native-1/app.log` 复制为 `$RUN/app.log`，截图存入 `$RUN/`。
   3. **脱敏检查**：`grep -rlF durio-synthetic-acceptance-70 /private/tmp/durio-t70-native-1 "$RUN" > "$RUN/redaction.txt"`，须无输出（grep 退出码 1）；有输出就停止并保留现场。
   4. **删除条目并确认**：`… product-item.sh delete "$RUN/keychain"`，须退出 0，并生成 `cleanup-confirmed`。产品的「删除配置」按设计不删钥匙串条目（裁定 Q2），所以这一步不能省。
   5. **清理 BASE**：只有前四步都成功后，才执行 `rm -rf /private/tmp/durio-t70-native-1` 并确认不存在；否则保留。

## 证明范围

本计划证明：
- 真实 WebView 中的状态行、说明与操作按钮，与宿主状态一致；
- 停用与撤权在原生应用里阻止新的发送，假上游没有收到请求；
- 删除后历史保留、钥匙串条目不随之删除；
- 凭证只由宿主读出，界面、日志与数据区不含明文。

本计划不证明：
- 在途 Run 的后续调用在中继被拒（端到端用例已证明）；
- 签名重建后的稳定性（票 74）。

## 脚本与合成测试

- `scripts/keychain-acceptance/product-item.sh`：票 69 的 B 辅助脚本，新增 `DURIO_ACCEPTANCE_ACCOUNT` 白名单（`durio-acceptance-69`／`-70`，默认 69），票 69 的行为不变。
- `scripts/keychain-acceptance/keychain-acceptance.test.mjs` 新增 2 个用例：
  - 指向 70 时，前置、确认、删除、事后查询的四次 `security` 调用都带 `-a durio-acceptance-70`；
  - 其他引用名（`opendesign`、`durio-probe`、`durio-acceptance-76`、`durio-acceptance-70x`、空串）都退出 64，不建本轮目录，也不调用 `security`。

  证据：`../checks/red-product-item-account`、`green-product-item-account`（首次 GREEN 失败：替换误改了注释行，原样保留）、`green-product-item-account-2`。
- 改动 `product-item.sh` 后，票 69 `pinned-identities-2.txt` 中该脚本的 SHA-256 不再适用。票 69 的 B 已通过，若要重跑须重新固定。
