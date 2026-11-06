# 验收契约（docs/acceptance）

durio macOS 初版的产品整体验收契约。2026-11-01 由质量票 [各阶段的产品质量预算、支持矩阵与整体验收如何确定？](../../.scratch/durio-macos-v1/issues/23-quality-and-acceptance.md#answer)（收口后，见[票 40](../../.scratch/durio-macos-v1/issues/40-scope-and-acceptance-consolidation.md#answer)）转录；实现启动后以本目录为验收来源。

| 文件 | 内容 | 何时改 |
| --- | --- | --- |
| [support-matrix.md](support-matrix.md) | 3 维支持矩阵：平台、Provider 与入口、模型服务路径 | 取得实测证据后改取值 |
| [budgets.md](budgets.md) | 5 个观察值 | P4 记录一次 |
| [stages/p0.md](stages/p0.md)…[p4.md](stages/p4.md) | 各阶段清单：能力→责任票→场景／不变量→证据（自动／手动）→结果 | 实现前冻结；结果写在末尾「结果」表 |

规则：结果取通过／失败／未验证／不适用；门槛行任一非通过则该阶段不通过；证据只分自动测试／手动确认；观察值只记录不判定。术语见仓库根 `GLOSSARY.md`。初版不设无障碍验收、容量声明、负载剖面、证据层分级与 Tier B 发行验收（票 40）。
