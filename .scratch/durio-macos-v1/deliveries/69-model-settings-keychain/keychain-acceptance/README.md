# 票 69 待授权：真实登录钥匙串验收计划

本票尚未获准读写真实钥匙串。下列 A、B 两项只在用户明确授权后执行；在此之前，结论只来自合成测试：平台接缝的 `FakeCredentials`、OSStatus 归类、查询字典核对（`keychain::tests`），以及辅助脚本在假 `security` 上的分支测试（`scripts/keychain-acceptance/keychain-acceptance.test.mjs`）。

**不在本轮范围**：真实 API Key、真实模型调用、锁定整个登录钥匙串、修改 ACL 或做拒绝诊断，以及票 74 的签名重建验收。

## 共同前提

### 固定对象

执行前逐项核对票 69 Delivery record「执行前固定对象」中记下的值（原始输出见同目录 `pinned-identities.txt`），任一项不符就停止。不能就地重建或改用其他提交；需要重建时，先重新固定并更新记录。

- worktree `HEAD` 的完整哈希：`git rev-parse HEAD`。
- 本计划与两个脚本的 SHA-256：`shasum -a 256 <路径>`。
- A 用的测试二进制：路径、SHA-256、`codesign -dvvv` 输出的 CDHash（`-dv` 不显示 CDHash）。`run-seam-probe.sh` 会自动核对 SHA-256。
- B 用的 debug 宿主 `target/debug/durio-desktop`：路径、SHA-256、CDHash。启动前手工核对。

### 目标：登录钥匙串文件

- 产品接缝 `durio_platform::login_keychain()` 打开 `<账户主目录>/Library/Keychains/login.keychain-db`。账户主目录取自 passwd 记录，不受 `HOME` 影响；B 会把 `HOME` 换成隔离目录。
- 读取与覆盖查询只设 `kSecMatchSearchList = [该文件]`，新建只设 `kSecUseKeychain = 该文件`，都不设 data protection 标志。因此操作不经默认搜索列表，也不经默认钥匙串（票 69 提交 `4f038a86`）。
- 两个脚本给每个 `security` 调用显式传入同一路径。路径由 `dscl . -read /Users/<当前用户> NFSHomeDirectory` 得出，并记在证据里。`DURIO_SECURITY`、`DURIO_LOGIN_KEYCHAIN` 只供合成测试使用，真实执行时不得设置。
- `security` 只用 `find-generic-password` 与 `delete-generic-password`，不加 `-g`／`-w`，不输出值。

### 结果判定与停止

- 只有「退出码 44，且 stderr 恰为 `security: SecKeychainSearchCopyNext: The specified item could not be found in the keychain.`」算**明确不存在**。只有这个结果能通过前置检查，或确认清理成功。
- 拒绝（如 -25293、-128）、不可用（如 -25308 不允许交互、钥匙串不存在）、解锁失败与未知错误都一律停止。退出码、stdout、stderr 原样保存在证据目录。真实输出若与上面的文本不同，脚本也会停止，交用户核对，不放宽匹配。
- **钥匙串授权或解锁对话框**：执行者停止操作并告知用户，由用户决定允许、拒绝还是取消。执行者不代点，也不自动重试。用户拒绝或取消时，本轮按失败处理。
- **失败或清理未确认时**：保留现场，包括钥匙串条目、隔离数据区和全部证据，然后报告。只有该条目被确认是本轮所建（见下）后，才可由用户决定是否手工删除。

脚本退出码如下。

| 码 | 含义 |
| --- | --- |
| 0 | 完成（A 为测试二进制通过且清理已确认） |
| 2 | 未设 `DURIO_KEYCHAIN_PROBE=authorized` |
| 3 | 前置检查发现条目已存在 |
| 4 | 结束或删除后条目仍存在 |
| 5 | 前置条件不符：输出目录已存在、二进制哈希不符、登录钥匙串文件不存在 |
| 6 | `security` 给出「明确不存在」以外的失败 |
| 7 | B：不能确认条目由本轮新建 |
| 8 | A：输出中出现合成值 |
| 9 | B：缺少本轮标记，或本轮已清理 |
| 其他 | A：测试二进制自己的退出码（此时清理已确认） |

### 「本轮创建」标记

只清理确认由本轮新建的两个合成条目。创建结果不明时不删除。

- **A**（service `app.durio.desktop.dev.keychain-probe-69`／account `durio-probe`）判定条件依次是：
  1. 脚本前置查询为明确不存在（`precheck.*`）。
  2. 测试经接缝读到 `Missing`。
  3. 新建返回成功。
  4. 用独立于接缝的查询，在登录钥匙串文件中找到该项，并打印 `CREATED`。

  满足这四条后，测试才会在失败时删除该项。正常路径下测试自删，并打印 `DELETED`。新建失败时测试不删除。脚本事后查询：结果为明确不存在才写 `cleanup.txt: confirmed-missing`；该项仍存在时退出 4，查询失败时退出 6，两种情况都保留现场。
- **B**（service `app.durio.desktop.dev.model-service`／account `durio-acceptance-69`）判定由 `product-item.sh` 在本轮目录中写下标记：
  1. `precheck`：明确不存在后，写 `precheck-missing`，内容为前置检查的 UTC 时间。
  2. `verify-created`：该项在登录钥匙串文件中（stdout 第一行为 `keychain: "<登录钥匙串路径>"`），且属性 `cdat` 不早于该时间后，写 `created-confirmed`。
  3. `delete`：只在已有 `created-confirmed` 且尚未清理时才执行。删除只做一次，不重试；再查询结果为明确不存在后，写 `cleanup-confirmed`。

  其他情况一律不删除。
- 手工处理残留时，先用 `security find-generic-password -s <service> -a <account> <登录钥匙串路径>`（不加 `-g`／`-w`）核对 `keychain:` 与 `cdat`，并与本轮前置检查的时间对照。确认后由用户执行 `security delete-generic-password -s <service> -a <account> <登录钥匙串路径>`。

### 执行顺序（A、B 都适用）

1. 运行，并取得结果。
2. 归档必要日志与截图到本轮证据目录。
3. 脱敏检查：`grep -rlF <合成值>` 在证据目录与隔离数据区中没有结果。
4. 记录清理结果：A 为 `cleanup.txt`，B 为 `cleanup-confirmed`。
5. 处理隔离数据区：只有 B 有隔离数据区。

失败或清理未确认时，停在当前步，不进入后续步骤。

## A. 接缝探测（命令行）

| 项目 | 内容 |
| --- | --- |
| 对象 | 登录钥匙串文件中 service `app.durio.desktop.dev.keychain-probe-69`、account `durio-probe` 的 generic password；值为合成的 `durio-synthetic-probe-value-1`、`-2` |
| 命令 | 在 worktree 根目录执行 `DURIO_KEYCHAIN_PROBE=authorized scripts/keychain-acceptance/run-seam-probe.sh .scratch/durio-macos-v1/deliveries/69-model-settings-keychain/keychain-acceptance/runs/A-<UTC 时间> <固定的测试二进制> <其 SHA-256>`。输出目录须尚不存在，父目录 `runs/` 先建好 |
| 流程 | 依次是：核对二进制哈希，确认登录钥匙串文件存在，前置查询（须为明确不存在），运行测试二进制（`--ignored --exact … --test-threads 1 --nocapture`：读到 `Missing`、新建、独立确认、读回、覆盖、读回、删除、读到 `Missing`），事后查询（须为明确不存在），最后 grep 合成值 |
| 影响 | 登录钥匙串文件中会短暂出现一项合成条目，其访问控制信任的是该测试二进制。不读取、不改动其他条目，也不接触 B 的产品条目 |
| 证据 | 输出目录中的 `identity.txt`、`precheck.*`、`probe.{stdout,stderr,exit}.txt`、`postcheck.*`、`cleanup.txt`、`redaction.txt`，失败时另有 `stopped.txt`。结论写回票 69 |
| 证明范围 | ④ 接缝在真实 SecItem API 与登录钥匙串文件上的新建、覆盖（含重复项改为 update 的路径）、读回与 `Missing` 归类。不证明产品签名身份下的 ACL 行为（属票 74） |

## B. 产品路径与一次本机假上游闭环（人工＋cmux-cua）

| 项目 | 内容 |
| --- | --- |
| 对象 | 登录钥匙串文件中 service `app.durio.desktop.dev.model-service`、account `durio-acceptance-69`（界面中的「凭证引用名」）；凭证值为合成的 `durio-synthetic-acceptance-69`；隔离数据区 `BASE=/private/tmp/durio-t69-b` |
| 上游 | **只用**本轮自建的假上游 `http://127.0.0.1:47069/v1`，端口固定为 47069。端口被占用时假上游以 `EADDRINUSE` 退出，此时停止，不换端口。不填写其他任何地址，不发起真实模型调用 |
| 证据目录 | `RUN=.scratch/durio-macos-v1/deliveries/69-model-settings-keychain/keychain-acceptance/runs/B-<UTC 时间>`（先 `mkdir -p "$RUN"`）；本轮目录为 `$RUN/keychain`（由 `precheck` 创建） |
| 影响 | 登录钥匙串文件中新增一项合成条目，由 debug 宿主创建；本机有一个只监听 127.0.0.1:47069 的假上游进程 |

步骤（在 worktree 根目录执行；任一步不符即停止）：

1. **核对**：`git rev-parse HEAD`、脚本与本计划的 SHA-256、`shasum -a 256 target/debug/durio-desktop` 及 `codesign -dvvv target/debug/durio-desktop` 的 CDHash 都与固定值一致。`env | grep '^DURIO_MODEL_'` 无输出。`$BASE` 尚不存在。取 GUI 锁。
2. **前置检查**：`DURIO_KEYCHAIN_PROBE=authorized scripts/keychain-acceptance/product-item.sh precheck "$RUN/keychain"`，须退出 0。
3. **预置工作台**：`.scratch/durio-macos-v1/deliveries/50-edit-and-save/scripts/desktop-check.sh seed "$BASE" "$BASE/project"`。之后再核对一次 `target/debug/durio-desktop` 的 SHA-256。
4. **假上游**：在另一终端执行 `DURIO_FAKE_UPSTREAM_KEY=durio-synthetic-acceptance-69 DURIO_FAKE_UPSTREAM_PORT=47069 apps/desktop/sidecars/node/bin/node scripts/fake-upstream/serve.mjs > "$RUN/fake-upstream.stdout.txt" 2> "$RUN/fake-upstream.stderr.txt"`。就绪行须为 `{"port":47069}`；进程退出（例如 `EADDRINUSE`）即停止。
5. **保存设置**：执行 `desktop-check.sh launch "$BASE"`。在「模型服务」中填写地址 `http://127.0.0.1:47069/v1`、model ID `fake-model`、凭证引用名 `durio-acceptance-69`、凭证 `durio-synthetic-acceptance-69`，然后保存。期望显示「已保存设置修订 1，重启 durio 后生效」，凭证「可用」，并截图。若出现钥匙串对话框，交用户处理。
6. **确认本轮新建**：`DURIO_KEYCHAIN_PROBE=authorized scripts/keychain-acceptance/product-item.sh verify-created "$RUN/keychain"`，须退出 0。
7. **重开读回**：⌘Q 后再次执行 `launch`。期望「设置修订 1」为本次实际选用，凭证「可用」，Run 面板「可派发」，并截图。
8. **假上游闭环**：发送一条含 `durio-fake:echo-key-stream` 的消息。期望输出为 `echo Bearer [REDACTED]`，Trace「凭证来源」为「登录钥匙串 durio-acceptance-69（设置修订 1）」，并截图。执行 `curl -s http://127.0.0.1:47069/__fake/requests | apps/desktop/sidecars/node/bin/node -e 'let s="";process.stdin.on("data",d=>s+=d).on("end",()=>console.log(JSON.stringify(JSON.parse(s).map(r=>({url:r.url,authOk:r.authOk,scenario:r.scenario})))))' > "$RUN/fake-upstream-requests.txt"`，只保存 URL、`authOk` 与场景，不保存请求头。期望该请求 `authOk: true`。
9. **结束**：⌘Q 退出 durio；在假上游终端按 Ctrl-D 使其退出；释放 GUI 锁。
10. **归档**：把 `$BASE/app.log` 复制为 `$RUN/app.log`，截图存入 `$RUN/`。
11. **脱敏检查**：`grep -rlF durio-synthetic-acceptance-69 "$BASE" "$RUN" > "$RUN/redaction.txt"`，须无输出（grep 退出码 1）。有输出时停止，保留现场并报告。
12. **清理**：`DURIO_KEYCHAIN_PROBE=authorized scripts/keychain-acceptance/product-item.sh delete "$RUN/keychain"`，须退出 0，并生成 `cleanup-confirmed`。
13. **隔离数据区**：第 10–12 步都成功后，才执行 `rm -rf "$BASE"`；否则保留。

证明范围：设置保存后，经登录钥匙串跨重启读回；凭证只由宿主读出，在假上游处验证通过；界面、日志与数据区不含明文。debug 宿主为 linker-signed ad-hoc 签名，不证明签名重建前后的稳定性（属票 74）。

## 脚本与测试

- `scripts/keychain-acceptance/run-seam-probe.sh`、`product-item.sh`：用法与退出码见各自文件头部。
- `scripts/keychain-acceptance/keychain-acceptance.test.mjs` 随 `pnpm test:fixtures` 运行，用假 `security` 回放以下合成结果：44／明确不存在、-25293、-128、-25308、解锁失败、未知错误、「钥匙串不存在」也报 44、44 但没有 stderr。测试不访问真实钥匙串。
- `scripts/fake-upstream/serve.test.mjs`：覆盖固定端口正常监听，以及端口被占用时退出、不换端口。

## 附记（2026-11-04）：B 第 2 步停止、脚本修复与重新固定

本节只追加说明。上文 A、B 的步骤、对象、停止规则与退出码表都不变。

- **A 已完成**：`runs/A-20261104T115055Z` 退出 0，结论记入票 69 Delivery record「真实执行（2026-11-04，用户授权）」。用户要求原样记入，不重跑。下文重新固定的 A 测试二进制只作记录；再次执行 A 须另行授权。
- **B 已停止**：`runs/B-20261104T115536Z` 在第 2 步停止。`product-item.sh precheck` 的查询结果为明确不存在，并已写下 `precheck-missing`；随后第 56 行的输出在 UTF-8 locale 下报 `unbound variable`，脚本退出 1。B 没有进入第 3 步，没有产生副作用。
- **修复**：提交 `5fa5da57` 把 `product-item.sh` 第 56、70 行中紧跟全角括号的 `$account`、`$keychain` 改为 `${account}`、`${keychain}`。判定逻辑、退出码与匹配文本都不变。`run-seam-probe.sh` 没有同类写法，未改动。合成测试新增了 C 与 UTF-8 两种 locale 下的输出路径用例，证据见 `checks/red-keychain-scripts-locale` 与 `green-keychain-scripts-locale`。
- **重新固定**：B 脚本与本计划的 SHA-256 都已改变，二进制也因 pre-commit 重编而须重建。因此上文「固定对象」引用的值（`pinned-identities.txt`、票 69「执行前固定对象」）不再适用于 B 的下一次执行。新值见同目录 `pinned-identities-2.txt` 与票 69 Delivery record「重新固定的对象（2026-11-04）」；原文件保留不改。B 第 1 步改为与新值核对，其中本计划的 SHA-256 以 `pinned-identities-2.txt` 记录的值为准。
- **B 的下一次执行**：从第 1 步开始，并使用新的 `runs/B-<UTC 时间>` 目录。旧目录 `runs/B-20261104T115536Z` 原样保留，不得复用：其中已有 `precheck-missing`，而 `precheck` 也要求本轮目录尚不存在。
