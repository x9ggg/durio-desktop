# 62 改动接受的对象身份

本地产品提交 `c627f2c1296c06964cd9ec4415cc3ed97a3e1531`，tree `1ba8e46819f1ba675e69f236d5945d0a3ab6eb1a`。产品基于 74 已验证的 `6196eec058d79688932c6bd025ef4dfe64aad870`，交协调者并入后续组合候选。62 保持 open，待独立复审。

批次卡片和 Inline Diff 记录宿主同次读取的对象身份与版本。原视图之后出现同名目录或同字节文件替换时，接受返回过时且整批不写接受决定。刷新后可审阅当前对象。已接受的对象之后被替换时回到待审阅，旧接受仍可查。

对象身份使用现有 `ObjectIdentity` 的摘要，SQLite 沿用版本 JSON，追加可选字段。旧记录原文保留。旧请求或历史接受缺少身份时，存在的对象需要重新审阅。确实不存在的版本仍可核实缺失。

| 检查 | 结果 |
| --- | --- |
| 宿主复现 | 在 `5dd165f2` 上五个实际断言失败。首回执因首次编译生成 `gen/schemas` 标为 [SOURCE_CHANGED](checks/host-red/receipt.json)，精确输入复取为有效 [RED](checks/host-red-source/receipt.json) |
| 组合宿主 | [8 项通过](checks/host-green/receipt.json)，覆盖两种旧视图、读回、兼容、正常接受与登记根。[产物绑定](checks/host-green-binding.json) |
| 界面 | 三个身份传递入口 [RED](checks/node-red/receipt.json)，10 项 [GREEN](checks/node-green/receipt.json)。卡片与 Diff 丢失身份变体分别有效 [KILLED](checks/node-mutant-card-compare.json) 和 [KILLED](checks/node-mutant-diff-compare.json) |
| 产品提交 hook | [PASS](checks/product-hook-2.stderr.txt)，Rust 工作区 1069 通过、26 忽略，Desktop 416、Gateway 48、脚本 135 通过。首次 [TS2741](checks/product-hook.stderr.txt) 的旧夹具已补齐。[最终提交与实际编译绑定](checks/product-hook-2-binding.json) |
| 质量 | [Rust](quality/crapper-rust.txt) 修改函数 CRAP 最高报告值 9.0，[TS](quality/crapper-node.txt) 修改函数最高 4.0。[Rust dryer](quality/dryer-rust.txt) 无候选，[TS dryer](quality/dryer-node.txt) 的既有两个文案 switch 为不同枚举的映射 |

证据范围为合成宿主 Review、界面投影及项目正常检查。原生桌面接受仍待适用候选核验。临时夹具产物和首次无效、失败回执均已保留。详细步骤见 [执行记录](LOG.md) 和 [窗口释放](checks/product-hook-release.txt)。
