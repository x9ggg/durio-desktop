# T1 重跑：Apple Development 身份（Team 4WSZ5T33CY）签 A′/B′ 的 TCC（2026-11-09）

## 结论

**PASS。** A′ 首次访问「文稿」下的测试目录时弹出了 TCC 提示，用户点了「允许」。之后用同一个 HOME 启动重建产物 B′（cdhash 不同、DR 相同、Team 相同），访问同一目录时**没有任何提示**，并读到了 probe.txt。

- **授权**：用户已授权 T1，并选择「改用 Apple Development（推荐）」作为 Tier A 身份。本单只做 T1，没有涉及 R7、R2、R1。
- **默认数据区**：前后只做了 `stat`，87 项完全一致（`default-area-*.txt`）。
- **TCC**：没有重置，没有运行 tccutil，也没有修改系统设置。
- **真实模型请求**：0 次。没有配置模型服务，也没有发送任何内容。

## 对象（[identity.txt](identity.txt)、[b-precheck.txt](b-precheck.txt)）

| 对象 | 路径 | CDHash | Team |
| --- | --- | --- | --- |
| A′ | `/Users/nineofour/Durio-artifacts/2026-11-09/k2ad/a/durio.app` | `bec636f2375a8b3fa6b0d369831b0a233a799ffa` | `4WSZ5T33CY` |
| B′ | `/Users/nineofour/Durio-artifacts/2026-11-09/k2ad/b/durio.app` | `70165cdf07ea673bc49859590a6644b5731fc475` | `4WSZ5T33CY` |

启动前逐一复核，两者的 `codesign --verify --deep --strict` 均为 exit 0，DR 相同，xattr 只有 `com.apple.provenance`，没有 quarantine。B′ 在启动前又复核了一次 cdhash。

## 步骤与观察

| 步 | 结果 | 证据 |
| --- | --- | --- |
| 准备 | 测试目录沿用 `~/Documents/durio-t1-20261109/probe.txt`。启动前 probe.txt 处于 iCloud `compressed,dataless` 状态（`dir-before.txt`）。私有 HOME 为 `/private/tmp/dt1ad-173059/home`，权限 0700 | `home-path.txt`、`dir-before.txt` |
| A′ 启动（pid 23992，09:30:59Z） | 用 `open -n --env HOME=… --stdout … --stderr … <A′> --args <目录>` 启动，使用的是全新数据区（核心库新建为 v40）。**弹出了 TCC 提示**：「"durio"想访问"文稿"文件夹中的文件。」说明为「durio 需要访问你选择的文稿项目目录，以浏览、编辑文件及执行已授权的开发操作。」按钮为 不允许／允许。我没有点击，通过 SendMessage 告知了 main | `shots/t1ad-a-02-desktop.png` |
| A′ 放行后 | 用户点了「允许」。界面显示「已打开并新登记 /Users/nineofour/Documents/durio-t1-20261109」，登记于 17:32:00，文件树中有 probe.txt。打开 probe.txt 后，编辑器显示 `磁盘版本 e27bc5e1 · 36 B`，与磁盘文件 SHA-256 `e27bc5e1…1250` 一致（`probe-sha.txt`）。读取触发了 iCloud 物化：09:32:33Z 起 probe.txt 不再是 dataless（`probe-materialized.txt`）。A′ 窗口在后台时，Monaco 编辑区截图是空白，但宿主报告的磁盘版本哈希可以证明已经读到文件内容 | `shots/t1ad-a-03…06*.png` |
| A′ 退出 | 按 ⌘Q →「确认退出并停止活动」退出，23992 已不在进程表中 | — |
| B′ 启动（pid 25701，Gateway 25760，09:34:00Z） | 使用同一个 HOME（核心库已就绪 v40，上次正常退出）。**没有 TCC 提示**：17:34 和 17:35 的两张桌面截图里都没有系统对话框。界面显示「已切换到已登记的文件夹 /Users/nineofour/Documents/durio-t1-20261109」，状态为「可用 · 文件夹非空」。打开 probe.txt 后，编辑器显示 `durio T1 synthetic probe 2026-11-09`，磁盘版本为 `e27bc5e1 · 36 B` | `shots/t1ad-b-01-desktop.png`、`shots/t1ad-b-03-probe-open.png`、`shots/t1ad-b-04-desktop-after-read.png` |
| B′ 退出 | 按 ⌘Q →「确认退出并停止活动」退出。stderr 记录 Gateway 进程组 25760 `OnTerminate`，25701 和 25760 均已不在 | `shots/t1ad-b-05-quit-dialog.png`、`b.stderr.txt` |

## 解读

- **A′ 重新弹出提示**：用户此前已对 Durio Dev 签名的 A 点过「允许」，这次又弹出提示，符合「新身份的 DR 不同，TCC 不沿用旧记录」的预期。这也说明本轮开始时 TCC 没有按某种已有身份放行，B′ 不弹提示不能归因于旧授权的残留。
- **B′ 不弹提示**：B′ 与 A′ 是不同的 cdhash（重建产物），但 DR 与 Team 相同。TCC 对「文稿」的授权按 DR／身份匹配，没有绑定到 cdhash，因此重建后不会重新弹出提示。这与上一轮 Durio Dev 的 T1 结论一致；那一轮的 Keychain 失败来自 partition list 按 cdhash 匹配，与 TCC 无关。
- **限制**：「没有提示」依据的是 B′ 运行期间的两次桌面截图，以及产品在访问目录、读文件时都成功了。期间没有连续监视 UserNotificationCenter，也没有读取 TCC.db 或统一日志。如果真的弹出提示，访问会被阻塞，读取不会成功，所以中间漏掉提示的可能性很低。

## 遗留

- 系统隐私设置里可能新增了 Apple Development 身份对「文稿」的授权记录（`app.durio.desktop.dev`），我没有清理。
- probe.txt 已从 iCloud 物化回本地，内容未变。T1 目录和文件保留，等协调者决定如何处理。
- 私有 HOME `/private/tmp/dt1ad-173059` 保留，里面只有本次的产品数据区，没有秘密，重启后会被清理。
- cmux 的 `capture_scope` 临时切到 desktop 用来截桌面图，结束后已恢复为 window。
