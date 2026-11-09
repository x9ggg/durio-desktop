# R7／R2：固定开发数据区首启与真实凭证（2026-11-09）

## 结论

**R7 在第 4 步触发停止条件「迁移被拒」，已停下交用户决定。R2 未开始。**

A′ 首启时先写好了迁移前快照，但升到 v34 的迁移失败（`duplicate column name: process_started`）。整个升级已经回滚，核心库仍是 v33。启动被阻止在第 2 步，后三步没有执行，Gateway 也没有启动。这与票 72 在合成 72/v33 分叉上的回归预期一致。没有做任何修复或恢复。

- **授权**：用户原话「授权 R7」「授权 R2」「继续 R7」，cmux 驱动属于 R9。本单不含 R1、R5、R6、R8。
- **真实模型请求**：0 次。没有打开设置，也没有任何钥匙串操作。
- **应用现场**：pid 30339 保持运行，停在「启动诊断」页。触发停止条件后没有发送信号，也没有走退出流程，退出与否交给用户决定。

## 1. 收束写入者（09:40:14Z）

- 进程表里没有 durio、durio-supervisor 或 Gateway 进程。
- `lsof +D <数据区>` 没有输出（exit 1）。
- `run/` 下的 `supervisor.sock`、`gateway.sock` 是 11-06 06:06 遗留的陈旧 socket，没有进程持有。

## 2. 完整备份（`/Users/nineofour/Durio-artifacts/2026-11-09/r7-backup/`，不在 iCloud 中）

- 用 `ditto` 复制。44 个普通文件逐个比对 SHA-256，全部一致；目录结构也一致。证据为 `r7/source.sha256` 与 `r7/backup.sha256`，两份逐字节相同。
- 两个陈旧 socket 无法复制，ditto 报 `Operation not supported on socket`，记录在 `r7/source-sockets-not-copied.txt`。
- 备份目录已执行 `chmod -R a-w`，之后没有再写入。

## 3. 现状记录（只读，在备份的临时副本上执行，原库未打开）

- 为避免读者改写备份里的 `-shm`，先把 `core.db`、WAL、SHM 复制到 scratchpad，SHA 与备份一致，再用 `file:…?mode=ro` 查询。
- `user_version=33`，`journal_mode=wal`，`integrity_check=ok`。
- 存在 72 分叉列：`tool_call.process_leader`、`tool_call.process_started`、`tool_call.handed_over_at`、`terminal_instance.process_started`、`run.reconciled_at`。另有 `attempt.abandoned_at`。
- 数据量：run 10 条，workspace 3 条，model_service 0 条。
- `backups/` 原有一份 `core-v7-01a1adc0-….db`，是 11-06 事故时从 v7 迁移前留下的快照。

## 4. Tier A 首启

- **对象**：`/Users/nineofour/Durio-artifacts/2026-11-09/k2ad/a/durio.app`。启动前复核 `verify --deep --strict` 为 0，CDHash `bec636f2375a8b3fa6b0d369831b0a233a799ffa`，Team `4WSZ5T33CY`（`r7/a-prelaunch-codesign.txt`）。
- **启动方式**：用 Finder 双击，没有覆盖 HOME。cmux 先在 Finder 中打开所在目录，截图为 `shots/r7-01-finder.png`。第一次用 background AX 双击，没有启动；第二次用 foreground 像素双击，在 09:42:01Z 启动了 pid 30339，ppid 1。

### 观察（`shots/r7-02-first-launch.png`，`r7/host.log.after` 最后一行）

| 项 | 结果 |
| --- | --- |
| ① 单实例 | ✓ 已独占应用数据区 |
| ② 数据目录与迁移 | ✗。上次退出：未正常退出（标记 51289）。完整性核对：quick_check 通过。版本：v33，需升到 v40 |
| 迁移前快照 | ✓ `backups/core-v33-01a1bfaf-a4c1-70d5-a128-447533b4dc84.db`，483328 B，sha256 `7a961f79037a39f05310c5114275971f3f04cdb53e722f00f77871dc6289bf82`。界面、host.log 与磁盘重算的 SHA 一致 |
| 迁移 | ✗ 升到 v34 失败：`duplicate column name: process_started`，整个升级已回滚，核心库仍为 v33。host.log 中 `state: migrationFailed, failedVersion: 34` |
| ③ 隔离自检／④ Gateway／⑤ 工具链核对 | 前一步未完成，没有进行。进程表中没有 Gateway（Node）进程 |
| 迁移进度界面 | 没有观察到。失败发生在首次截图之前，界面直接显示诊断结果 |
| 系统提示 | 没有。`pgrep -x SecurityAgent` 无命中 |

### 数据区变化（`r7/before-after.diff`、`r7/area-after-ls.txt`）

- 新增 v33 快照，内容的 `.dump` SHA 与启动前相同（`99c02d0f…`）。
- `core.db` 的字节变了，`core.db-wal` 和 `core.db-shm` 消失，说明 WAL 已经并入主文件。复制一份后用 `immutable=1` 只读查询：`user_version=33`，`.dump` SHA 同为 `99c02d0f…`，逻辑内容与启动前一致。
- `exit.marker` 由 `51289` 变为 `30339`，是当前运行实例写入的。`durio.lock` 没有变化（0 B）。
- `logs/host.log` 追加了 1 行本次启动记录。
- `logs/gateway.log` 从 25 行／3323 B 被裁剪为最后 11 行／1471 B，mtime 保持 11-06 不变，权限改为 0600，`logs/` 目录也改为 0700。这是产品启动时的日志保留或权限收紧行为，完整原件保存在备份中。
- `run/` 新增 `activate.sock`。

## 5. 未执行与缺口

- R7 第 5 步中的「Gateway 正常、Run 面板正常」无法核验：启动被阻止，Gateway 没有启动。
- R2 全部未执行。没有打开设置，没有查询或写入钥匙串，也没有 SendMessage 请用户输入。
- 「迁移进度界面」没有观察到，「旧构建拒绝新 schema」不在本次范围内。
- 后续处理需要用户裁定，例如：保留现场；换用新数据区；从备份或快照恢复；为这条 72/v33 分叉提供迁移或修复路径。本单不预设。

## 6. 用户裁定后续接（「归档分叉，用全新数据区（推荐）」）

### 6.1 关闭被阻止的实例
- 对 pid 30339 发送 ⌘Q，弹出「退出 durio」对话框（`shots/r7-03-quit-dialog.png`），用 AX 点击「确认退出并停止活动」。
- 进程已退出，没有发送信号。`lsof +D` 无输出。
- 退出后 `exit.marker` 恢复为 `51289`：产品在退出时还原了启动被阻止前的标记。

### 6.2 归档（`archive/`）
- 09:45:28Z 用 `mv` 把 `app.durio.desktop.dev` 改名为同级的 `app.durio.desktop.dev.v33-fork-20261109`。
- 改名前后 43 个文件的 SHA 一致（`pre-mv.sha256` 与 `post-mv.sha256` 逐字节相同），非普通文件清单也一致。
- 原路径已不存在。`r7-backup` 保持只读，未改动。

### 6.3 新数据区首启
- 09:45:36Z 在 Finder 中用前台像素双击 A′。启动后宿主 pid 为 31982（ppid 1），Gateway pid 为 32000（随包 Node）。截图为 `shots/r7-04-fresh-launch.png`，日志为 `archive/fresh-host.log`。
- **建库**：直接建立 v40（`schema.kind=created`）。界面显示「已建立新的核心库：新数据区，核心库 v40」。
- **快照**：没有生成，也没有 `backups/` 目录。界面显示「迁移前快照：新数据区，没有需要保护的数据」，与 `protect()` 对新数据区的处理一致。
- **五步**：
  - ① 单实例 ✓
  - ② 数据目录与迁移 ✓：上次退出为正常，完整性核对未执行
  - ③ 隔离自检 ✓
  - ④ Gateway ✓：1 次尝试，协议 v11，Node v26.13.0，控制通道握手成功
  - ⑤ 工具链核对「–」：状态为 checked，CLT present，已登记工具 0 个
- **Run 面板**：显示「不可派发 Run：未配置模型服务」，隔离自检通过，尚未打开文件夹。这是未配置状态下的预期结果。
- **系统提示**：没有，SecurityAgent 无命中。

## 7. R2

- **前置**：用 service `app.durio.desktop.dev.model-service` 和 account `opendesign-p1` 精确查询，exit 44，stdout 为空，说明不存在同名条目（`r2/precheck.*`）。
- **填写**：用 cmux 先通过 AX 聚焦输入框，再前台键入。填写内容：地址 `https://amr-link.open-design.ai/v1`，model ID `deepseek-v4.1-flash`，凭证引用名 `opendesign-p1`；服务名称保留默认值 OpenDesign。截图 `shots/r2-01-fields-filled.png` 核对无误，没有首字符被吞，截图时凭证框为空。
- **交接**：已用 SendMessage 告知 main，等用户本人输入凭证。
- **用户输入**：用户本人输入了凭证并保存，协调者转述原话为「已保存」，没有提到弹窗。用户操作期间我没有截图，也没有触碰窗口。等待期间每 0.5 秒运行一次 `pgrep -x SecurityAgent`，并对条目做精确存在性查询，命中即止（`r2/securityagent-watch.txt`），全程 0 次命中。
- **条目创建**：条目在 09:50:26Z 出现。只读了属性，没有读值：位于 `login.keychain-db`，类型 `genp`，`acct=opendesign-p1`，`svce=app.durio.desktop.dev.model-service`，`cdat`／`mdat` 为 `20261109095026Z`。
- **保存后**（`shots/r2-02-after-save.png`，凭证框为空，只显示占位文字）：
  - 「新 Run 此刻会选用」：设置修订 1，`OpenDesign · deepseek-v4.1-flash · https://amr-link.open-design.ai/v1`，凭证为登录钥匙串中的 opendesign-p1。
  - 已保存设置修订 1（17:50:26）的命名凭证状态为 **可用**，说明为「登录钥匙串中有命名凭证「opendesign-p1」；值不显示」。
  - 服务状态为 **启用**。
- **精确回验**：09:51Z 再查一次，exit 为 0（`r2/postcheck.*`），没有读取值。
- **脱敏检查**（`r2/redaction.txt`）：
  - 我不知道凭证值，所以无法按值 grep，只能做以下几项检查：
    - 在数据区和本证据目录的文本文件中查找类凭证模式，`sk-…`、`Bearer <token>`、`api_key=` 的命中数均为 0；
    - 在 core.db 副本中查看 `model_settings`，只含 label、base_url、model_id、credential_name 和时间，没有值列；
    - 人工查看两张 R2 截图，凭证框都是空的。
  - 限制：截图是 PNG，无法 grep；如果凭证不符合上述模式，扫描检测不到。要按值核对，需要用户本人在本机自行 grep。
- **模型请求**：0 次。没有打开文件夹，也没有发送任何输入。

## 8. 退出

- 09:51 对 pid 31982 发送 ⌘Q，然后点击「确认退出并停止活动」。31982 和 Gateway 32000 均已退出，没有发送信号。
- `lsof +D` 无输出。`exit.marker` 为空（0 B，表示正常退出）。`run/` 下只剩 `activate.sock`。
- gateway.log 末行为 `control channel closed; exiting`。最终 host.log 存为 `r2/host.log.final`。
- 退出前后 SecurityAgent 均无命中。

## 9. 现场

- 归档：`~/Library/Application Support/app.durio.desktop.dev.v33-fork-20261109/`（v33 分叉，含 v7 与 v33 两份快照）。
- 只读备份：`/Users/nineofour/Durio-artifacts/2026-11-09/r7-backup/`。
- 新数据区 `app.durio.desktop.dev/`：v40，设置修订 1，正常退出。
- 钥匙串条目 `app.durio.desktop.dev.model-service`／`opendesign-p1` 保留，供 76 使用。
