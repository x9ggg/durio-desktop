# #62 重命名同时绑定源和目标

产品 `af5b1966515abf2cf148853dc91db44514e32b63`，tree `a9113f75fa89fb39f5607a33fedceaee92b2c3e8`，父提交 `4b4e0db9665178d3529c825ed0016d114ee3eaf7`。票 62 保持 open，待受影响 Spec 和 Standards 复审。

卡片与 Inline Diff 展示原路径现在的版本。逐文件、整批与 Inline Diff 都携带两侧的对象身份和版本，宿主从登记的 Workspace 根读取并核对两侧。任一侧的对象身份或版本变化都让旧视图过时，重新读取后的已确认对象可以审阅。接受记录沿用版本 JSON，追加可选的原路径快照。旧目标单侧决定仍作为历史，当前状态要求两侧匹配。

| 检查 | 结果 |
| --- | --- |
| 修复前复现 | 宿主 3 项、前端 1 项业务 RED，沿用原始回执 |
| 最终受影响回归 | 宿主 3 项、前端 11 项 GREEN |
| 正常提交 hook | `pnpm check` PASS。Rust 工作区 1086 通过、26 默认忽略，Desktop 419、Gateway 48、脚本 136 通过 |
| 同次质量采集 | 变更函数最高 CRAP Rust 9.0、TypeScript 6.1。dryer 0.8 仅匹配既有的两个不同枚举文案 switch |

外层 zsh 捕获脚本在提交完成后遇到 `read-only variable: status`。原始 hook JSON 的 PASS 和 `exitCode: 0`、提交树回读与平台编译绑定均在归档中。原生桌面验收待适用候选。

[执行记录](LOG.md) · [原始检查归档](checks.tar.gz) · [SHA-256](checks.sha256)
