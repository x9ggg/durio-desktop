# T1 复核（最终 A/B，Apple Development 4WSZ5T33CY）

**PASS（A、B 均不弹）。** 目录 `~/Documents/durio-t1-20261109/probe.txt`（36 B，sha256 `e27bc5e1…1250`），私有 HOME `/private/tmp/dt1c-192152`（全新数据区）。

| 步 | 结果 | 证据 |
| --- | --- | --- |
| A（CDHash 5dfe72ac…，pid 81957） | `open -n --env HOME … --args <目录>`：桌面截图无 TCC 对话框；「已打开并新登记」，打开 probe.txt 显示内容与磁盘版本 e27bc5e1；正常退出 | `a-01-desktop.png`、`a-02-probe-open.png` |
| B（CDHash 5656207c…，pid 82554，同一 HOME） | 无 TCC 对话框；「已切换到已登记的文件夹」，probe.txt 内容一致；正常退出 | `b-01-desktop.png`、`b-02-probe-open.png` |

符合预期：A 与 A′ 的 DR 相同（Apple generic＋leaf CN），A′ 上轮已获用户「允许」，故 A 不重弹。限制：依据为桌面截图与读取成功，未连续监视 UserNotificationCenter、未读 TCC.db。启动前 probe.txt 为 iCloud dataless，读取后物化（`dir-before.txt`／`dir-after.txt`）。
