# 票 63 评审修复交付

本轮处理 Spec 1 与 Standards 1–2，涉及票 53 的基线及批次结果捕获、票 62 的审阅和接受、票 63 的恢复。独立工作树为 `/Users/nineofour/.codex/worktrees/durio-p1-review-fix63/Durio-desktop`，分支 `codex/p1-review-fix63`。从固定 INT `9be731f64c6a071ef3530f75191894a29190d11c` 开始，包含 74 修复及后续纯档案 tip `5c343662`。原评审和旧交付留在各自候选。

- 恢复边界产品提交 `3e3bddc01690cf4b803bcb7a0ce7a2f5ee9c4c5d`，tree `73a2776c1edb58f5b85ef9b6d6a32052d8734e60`。
- 最终产品提交 `bf9a9d4fa3c63142a3b52c4f64c4aa0216d06a99`，tree `aa8d732cdc9355b6273f81a0ed7cc961b9a14034`。正常 hook 的暂存树和提交树一致。

## 行为

- 基线和批次结果从登记的 Workspace 对象打开，涵盖正常收束和人工解除遗留写入者。根身份失效后，捕获保存缺口，审阅继续读取历史基线，当前磁盘侧显示无法读取，已过时的接受请求不生效。替换目录内容不进入 Blob。
- 检查点增加可空 `object_identity`，以对象身份和内容版本共同核对已有恢复目标。预检与写入边界识别同名、同字节或同链接目标的替换对象。旧检查点仍可读，缺身份的现有目标报告无法确认，已经确认不存在的目标仍可在安全父路径恢复。迁移只追加一条，协议不变。
- CleanOnly 的子项必须等被选中的父项成功恢复，并打开父项实际建立的目录。发生冲突、写失败或父目录被替换时，受依赖子项跳过，独立无冲突项仍执行。文件读取、临时对象、重命名及删除使用已打开的父目录描述符。
- 祖先查找使用 O_SEARCH，逐分量保留 O_NOFOLLOW。可达但不可枚举的祖先保持可用。捕获枚举根与子目录时按实际读取权限打开。实时文件版本读取沿用检查点的 50 MB 边界。

## 验证

| 检查 | 实测 |
| --- | --- |
| [原始 RED](checks/red-2/receipt.json) | 10 项均命中业务失效。首轮借用编译失败单列保留。 |
| [父项依赖 RED](checks/dependency-red/receipt.json) | 预检冲突的父项已有普通替换目录时，原修复仍会将子项写进去。 |
| [权限兼容 RED](checks/search-red/receipt.json) | 0111 祖先让真实结算捕获误判合法路径。 |
| [最终 GREEN](checks/search-green/receipt.json) | 11 项全部通过，含替换根、同名对象、CleanOnly 和只查找权限。 |
| [最终插桩控制](checks/search-coverage/receipt.json) | 117 通过，6 ignored。含正常恢复、部分失败、历史 NULL、旧库升级、用户确认解除和真实 Gateway。 |
| [质量测量](QUALITY.md) | 56 个变化生产函数 CRAP 均 < 10，最高 9.2362。Dryer 仅报告未改的既有查询包装。首个产品提交的两个定点变异均 KILLED。 |
| [最终普通提交 hook](checks/normal-hook-search/result.json) | 协议、格式、类型、Clippy、Desktop 402、Gateway 48、脚本 130、Rust 997 通过，25 ignored。 |

[最终源绑定](checks/source-binding-final.json)逐项核对 GREEN 和插桩检查的 193 个输入与最终产品字节完全一致。首次正常 hook 缺 74 新夹具的固定 Codex sidecar，补齐并按锁定哈希核验后通过。首个 GREEN 临时目录夹具名碰撞、各次原始输出、源补丁、测试二进制 SHA 和窗口释放记录见[执行记录](LOG.md)。

## 适用范围

目录描述符消除后续系统调用重新解析父路径的机会。票 09 保留同一父目录内最后一次叶对象核验与系统调用之间的外部写竞争，逐项结局仍按实际磁盘判断。对象身份包含设备号，设备号变化后自动恢复按无法确认处理。既有外部植入 hardlink 的决议沿用。

本轮使用合成 macOS 宿主、Gateway、Pi 与监督器。原生 GUI、真实服务、Keychain 与签名的接受留在各自验收层。此分支交协调者整合和独立复审，票 63 保持 open。
