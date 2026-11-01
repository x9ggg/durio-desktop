# 验收契约（docs/acceptance）

durio macOS 初版的产品整体验收契约。首版于 2026-11-01 由质量票 [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](../../.scratch/durio-macos-v1/issues/23-quality-and-acceptance.md#answer) 的决议转录而来，不新增决策；实现启动后以本目录为验收来源。

| 文件 | 内容 | 何时改 |
| --- | --- | --- |
| [support-matrix.md](support-matrix.md) | 十一维支持矩阵；每格＝取值＋证据指针＋实测日期＋被测版本 | 只在取得实测证据后改取值 |
| [budgets.md](budgets.md) | 全部质量预算、声明容量、负载剖面；末尾为修订记录 | 只经修订记录改动 |
| [stages/p1.md](stages/p1.md)…[p4.md](stages/p4.md) | 各阶段清单：能力→责任票→场景／不变量→证据层→性质（门槛／观察） | 实现前冻结；按责任票修正须记修订记录 |
| [runs/](runs/README.md) | 每次阶段验收运行的验收记录，只追加 | 只追加，不回改清单 |

规则摘要：结果取通过／失败／未验证／不适用；门槛项任一非「通过」则该阶段不通过；观察项必须声明转为门槛的阶段（最晚 P4）；时延预算写 P50 目标与上限，取样 5 次按最差一次判上限；失败后不得为通过而放宽阈值。证据层 L1 离线自动检查、L2 集成验证、L3 真实 Provider 记录、L4 macOS 人工操作。全部数值只声明在参考机（MacBookPro18,1、Apple M1 Pro、32 GB、macOS 27.2）上成立；`tauri dev` 下的数值不算证据。术语见仓库根 `GLOSSARY.md`。
