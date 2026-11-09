# K2／T1 结果：票 74 稳定签名 A／B 重建前后的 Keychain 与 TCC（2026-11-09）

## 结论

| 项 | 结论 |
| --- | --- |
| **K2**（Keychain） | **FAIL**。B 是同一 DR 的重建产物，读取 A 建立的条目时弹出了系统钥匙串访问提示，用户处理后才能读取。 |
| **T1**（TCC 文稿） | **PASS**。A 首次访问时弹出 TCC 提示，用户点了「允许」；之后 B 访问同一目录不再弹出提示，也能读到文件内容。 |
| **Node 冒烟** | **PASS**。重签后的 Node 没有 hardened runtime 标志，但 A 和 B 的 Gateway 都能正常启动，协议 v11，Node v26.13.0。Pi 在 Node 中完成了 3 次假上游闭环，没有看到 JIT 相关失败。 |

- **授权**：用户原话为「授权 K2 和 T1」，cmux 驱动属于 R9。本次没有涉及 R7、R1、R2、R5、R8。
- **默认数据区**：`~/Library/Application Support/app.durio.desktop.dev/` 前后只做了 `stat`。排序后比较结果一致，87 项，见 `default-area-before.txt`、`default-area-after.txt` 和 `default-area-compare.txt`。
- **真实模型请求**：0 次。

## 执行对象（与 B2 路径不同）

- **为什么换路径**：B2 记录的已签 bundle 在 `~/Documents/...`，这个目录在 iCloud「桌面与文稿」同步范围内。A、B 几乎所有文件都被驱逐成 dataless：A 有 202/205 个，B 有 205/205 个。第一次 `open` 失败，报错为 `executable is missing`，LaunchServices 把它登记为 `no-info.plist, launch-disabled`，进程没有启动。逐个读取文件来物化之后，文件又会被重新驱逐。
- **改用的路径**：经协调者同意，用 `ditto --noextattr --noqtn` 复制到 `/private/tmp/k2t1-bundles/{a,b}/durio.app`，原件没有动。
- **复制后的核对**：按 R3 的 `a/b-binding.json` 和 `signed-{a,b}/record.json` 逐文件比对 SHA，204 个文件全部一致；`CodeResources` 为 `1ed83411…`，1 个符号链接不变。见 `copy-verify-{a,b}.json`。`codesign --verify --deep --strict` 均为 exit 0。cdhash 也一致：A 为 `65eddd3ba9a7…`，B 为 `5b1805a450e3…`，DR 相同。见 `copy-codesign-*.txt` 和 `identity.txt`。
- **quarantine 属性**：原件顶层 `.app` 带有 `com.apple.quarantine: 0081;00000000;;`，没有来源 agent，也没有 URL。冻结件 `r3-ccd84d80/a/durio.app.frozen-unsigned` 上也有。推测是 R3 在受沙箱的 agent shell 中创建或重命名 bundle 时由系统传播进来的，标志 0x0080 通常表示由沙箱进程创建。副本已去掉这个属性，只剩 `com.apple.provenance`。该 xattr 不属于代码签名，cdhash 不变。
- **启动方式**：只用 `open -n --env HOME=<0700 私有目录> --stdout … --stderr … <bundle> --args <路径>`。传入的路径参数会走产品的启动打开请求，也就是 `requested_folders` 到 `workbench.open`，从而打开 Workspace。所有退出都走产品自己的流程：⌘Q 后点「确认退出并停止活动」。没有向任何进程发信号，只有自己启动的假上游 serve 例外，向它的精确 PID 2546 发了 SIGTERM。

## K2（service `app.durio.desktop.dev.model-service`，account `durio-acceptance-k2`，值为合成值）

| 步 | 结果 | 证据 |
| --- | --- | --- |
| 1 前置 | 精确查询返回 44，stderr 为规定文本：PASS | `keychain/precheck.*` |
| 2 A（pid 8457，HOME `/private/tmp/dk2-163358/home`） | 数据区落在隔离 HOME 内。在设置中保存合成凭证：设置修订 1，凭证「可用」，**没有任何提示**。条目在 `login.keychain-db` 中，`cdat` 为 `20261109085540Z`，不早于前置查询时间。登记工具链后发送 `Check durio-fake:echo-key-stream`，输出 `echo Bearer [REDACTED]`；假上游记录 1 次请求，`authOk: true`。之后正常退出：PASS | `shots/k2-a-0*.png`、`keychain/created.*`、`fake-upstream-requests-after-A.txt` |
| 3 B（pid 10488，使用同一 HOME） | 启动时读取凭证，**弹出系统钥匙串提示**：「durio想要访问你的钥匙串中的密钥"app.durio.desktop.dev.model-service"。若要给予许可，请输入"登录"钥匙串的密码。」按钮为 ?／始终允许／拒绝／允许。弹窗进程为 SecurityAgent pid 10525。我没有点击，按要求停下并上报。用户输入了登录密码；协调者先转述为「允许」，后来用户补充说「已点始终允许」。放行后凭证「可用」，闭环成功，第 2 次请求时间为 09:03:37Z，`authOk: true`。这次发送的文本是 `xCheck durio-fake:echo-key-stream`，开头多出的 x 来自输入框的首字符问题，场景匹配不受影响。**结论：FAIL（出现了提示）**，放行后可用只作旁注 | `shots/k2-b-01-desktop-securityagent-window.png`、`k2-b-processes-at-prompt.txt`、`shots/k2-b-0[2-4]*.png`、`fake-upstream-requests-after-B.txt` |
| 4 清理 | `delete-generic-password` 返回 0；精确回验返回 44，stderr 为规定文本：PASS | `keychain/delete.*`、`keychain/postcheck.*` |

- **提示次数**：只观察到 1 个 SecurityAgent 实例，pid 10525，存活时间约为 16:58:39 到 16:59:28（+0800）。B 在 17:03 发送第 2 次请求后再检查，没有 SecurityAgent。但这期间没有连续监视，统一日志在本会话读不到（`log show` 输出 0 行），所以无法排除中间还闪过第二个对话框。用户说点了「始终允许」，最可能的情况是在这唯一一个对话框上点的。
- **「始终允许」的影响**：它会把 B 加进这个合成条目的 ACL。因此 B 在 17:03 的读取不再弹窗，**不能**当作「不重弹」的证据。条目已经删除，这个放行也随之失效，没有留下其他影响。没有改动任何其他 ACL、partition list 或信任设置。
- **脱敏**：在本目录和临时 HOME 中 grep 合成值，没有命中（`redaction.txt`）。假上游的 `/__fake/requests` 返回内容包含 Authorization 请求头，这里只归档了 ts、url、authOk 和 scenario。临时 HOME 和存放合成值的文件都已删除。

### 根因（推断，未证实）

- 条目位于旧式文件钥匙串 `login.keychain-db`，`version: 512`，`class: genp`。产品代码 `crates/platform/src/keychain.rs` 显式指定 `kSecUseKeychain`，而且按设计不设 `kSecUseDataProtectionKeychain`，原因是 Tier A 没有 Team ID。写入时也没有传入自定义 SecAccess，所以使用默认 ACL：信任创建它的应用，partition list 也由创建者推导得出。
- 推断依据：对没有 Team ID 的签名（A 和 B 都是 `TeamIdentifier=not set`，证书 Durio Dev 不受信任），系统写入 partition list 的是 `cdhash:<创建者 cdhash>`，而不是 `teamid:`。B 的 cdhash 和 A 不同，因此即使 DR 相同、交叉满足 DR，也会被当作另一个应用来提示。
- 未证实的原因：要读到这个条目的 ACL 或 partition list，只能用 `security dump-keychain -a`，它会导出所有条目；或者用需要登录密码的 partition 命令。两种都不在本单范围内，所以没有执行。
- 含义：在当前接缝下，即使稳定签名的 DR 不变，重建后读取钥匙串仍会重弹提示。票 21 的前提「访问控制靠稳定的签名身份」对旧式文件钥匙串加上无 Team ID 的组合不成立。需要产品层面的取舍，例如创建条目时显式设置 ACL 或 partition（比如按 DR 设置受信应用），或者改用有 Team ID 的身份。这一点交由协调者决定。

## T1（`~/Documents/durio-t1-20261109/probe.txt`，合成文本 36 B，SHA `e27bc5e1…1250`）

| 步 | 结果 | 证据 |
| --- | --- | --- |
| 1 建目录 | 先确认目录不存在，再由执行者创建（协调者更正：用户不需要动手） | `t1/dir-created.txt` |
| 2–3 A（pid 13366，新的私有 HOME `/private/tmp/dt1-170520/home`） | 以该目录作为启动打开路径。**出现预期的 TCC 提示**：「"durio"想访问"文稿"文件夹中的文件。」说明文字为「durio 需要访问你选择的文稿项目目录，以浏览、编辑文件及执行已授权的开发操作。」按钮为不允许／允许。我没有点击，通过 SendMessage 告知了 main | `shots/t1-a-01-desktop-window.png` |
| 4 A 访问 | 用户点了「允许」。界面显示「已打开并新登记」，文件树中有 probe.txt；编辑器读出的磁盘版本为 `e27bc5e1 · 36 B`，内容为 `durio T1 synthetic probe 2026-11-09`。之后正常退出：PASS | `shots/t1-a-0[2-4]*.png` |
| 4 B（pid 14638，使用同一 HOME 和同一目录） | **没有 TCC 提示**，也没有 SecurityAgent。界面显示「已切换到已登记的文件夹」，读出的内容和磁盘版本与 A 相同。之后正常退出：PASS | `shots/t1-b-01-desktop-window.png`、`shots/t1-b-02-probe-content.png` |

- **拒绝情况**：没有出现拒绝。
- **iCloud 影响**：probe.txt 在执行期间没有被驱逐（`ls -lO` 没有 dataless 标志），读取正常。
- **保留现场**：没有重置 TCC，没有运行 tccutil，也没有修改系统设置。系统隐私设置里可能留下了 `app.durio.desktop.dev` 对「文稿」的授权记录。T1 目录和 probe.txt 保留，等协调者决定如何处理。

## 遗留与缺口

1. K2 失败需要产品取舍，见上文根因部分；票 74 验收 5 中 Keychain 那一半不能通过。
2. 根因只是推断。确认需要用户另行授权读取 ACL／partition（需要密码），或者做一个只含单条目的独立实验钥匙串。
3. 实际执行路径是 `/private/tmp/k2t1-bundles`，不是 B2 记录的路径，重启后会消失。B2 原件放在 iCloud 同步的 Documents 下，后续 R7、76 若要使用，也会遇到同样的驱逐问题，建议把产物放到不同步的位置。
4. B2 原件和冻结件上的 quarantine `0081` 没有去掉，原件保持不动。
