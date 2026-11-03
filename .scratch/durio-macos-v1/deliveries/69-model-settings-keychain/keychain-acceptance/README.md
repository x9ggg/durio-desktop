# 票 69 待授权：真实登录钥匙串验收计划

本票未获真实 Keychain 读写授权。下列两项只在用户明确授权后执行；未执行前，结论只来自平台接缝的合成测试（`FakeCredentials`）与 OSStatus 归类单测。签名重建前后 Keychain 不重弹属票 74，不在此验收。

## A. 接缝探测（命令行，自动）

| 项目 | 内容 |
| --- | --- |
| 对象 | 当前用户登录钥匙串（file-based）中 service `app.durio.desktop.dev.keychain-probe-69`、account `durio-probe` 的 generic password；值为合成字符串 `durio-synthetic-probe-value-1／-2` |
| 动作 | `DURIO_KEYCHAIN_PROBE=authorized ./run-seam-probe.sh <新输出目录>`：先用 `security find-generic-password`（不带 `-w`，不输出值）确认不存在 → 运行被忽略的 `crates/platform/tests/keychain.rs`：读到 `Missing` → 经 `login_keychain().write` 新建 → 读回 → 覆盖 → 读回 → 删除 → 读到 `Missing` → 脚本再确认已不存在 |
| 影响 | 登录钥匙串中短暂出现一项合成条目，访问控制信任的是本次构建的测试二进制；不读取、不改动其他条目，不接触 durio 产品条目 `….model-service` |
| 清理 | 测试内 `Drop` 删除（含断言失败）；脚本事后核对，仍存在时以退出码 4 报告，可手工 `security delete-generic-password -s app.durio.desktop.dev.keychain-probe-69 -a durio-probe` |
| 停止条件 | 未设授权变量；探测项事先存在（退出码 3，不覆盖）；出现任何系统授权／解锁对话框（由操作者决定，脚本不代点）；任一步失败 |
| 证据 | 输出目录下 `cargo-test.stdout/stderr.txt`、`cleanup.txt`；结论写回票 69 |
| 证明范围 | ④ 接缝在真实 SecItem API 上的新建、覆盖、读回与 `Missing` 归类；不证明产品签名身份下的 ACL 行为（见 B 与票 74） |

## B. 产品路径（Tier A 或 debug 构建，人工＋cmux-cua）

| 项目 | 内容 |
| --- | --- |
| 对象 | service `app.durio.desktop.dev.model-service`、account `durio-acceptance-69`（界面「凭证引用名」）；凭证值为合成 `durio-synthetic-acceptance-69`，不是任何真实 API Key；隔离数据区（`HOME` 指向会话目录） |
| 前置 | `./product-item.sh check` 报「不存在」，否则停止核对来源 |
| 动作 | ① 不设 `DURIO_MODEL_*` 启动；「模型服务」填写地址 `http://127.0.0.1:<假上游端口>/v1`（或任意 https 地址，不发送请求）、model ID `fake-model`、引用名 `durio-acceptance-69`、凭证，保存 → 显示「已保存设置修订 1，重启 durio 后生效」「可用」 ② ⌘Q 后重开：「设置修订 1」为本次实际选用，凭证「可用」，Run 面板「可派发」 ③（可选，需另行允许本机假上游服务）发送 `durio-fake:echo-key-stream`，输出为 `echo Bearer [REDACTED]`，Trace「凭证来源」为「登录钥匙串 durio-acceptance-69（设置修订 1）」 ④ 退出后对隔离数据区 `grep -r durio-synthetic-acceptance-69` 无结果 |
| 影响 | 登录钥匙串新增一项合成条目；不发起任何真实模型调用 |
| 清理 | `DURIO_KEYCHAIN_PROBE=authorized ./product-item.sh delete`，再 `check` 为「不存在」；删除隔离数据区 |
| 停止条件 | 前置条目已存在；出现钥匙串授权对话框时由操作者决定允许或拒绝（拒绝即顺带验证「被拒绝」诊断，记录 OSStatus）；任何真实上游地址被填入 |
| 可选：拒绝诊断 | 在「钥匙串访问」中把该条目的访问控制改为需确认，重开 durio 后点「拒绝」：期望「设置修订 1 不可用 · …被拒绝（OSStatus -128）…不会改用其他凭证或服务」，Run 不可派发 |
| 不做 | 锁定登录钥匙串制造「不可用」（影响整个会话），由合成测试覆盖 |
