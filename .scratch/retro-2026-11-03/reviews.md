# 环境维护独立复核

两个 reviewer 以无继承上下文分别进行 Standards／Spec，只读核对同一候选、适用约定和用户授权；没有改真实索引、hook 或产品文件。后续仅定向核对修复与直接风险，复用仍适用的检查。

## r1

候选：[review-candidate.json](review-candidate.json)，18 文件。

- Standards：1 项明确 P2，0 硬违规、0 可选建议。纯文档分支提前放行，工作区 Prettier 配置可掩盖暂存文档不合规。
- Spec：2 项 P2。除同一配置问题外，目标测试因 `UNRELATED_SETUP_ERROR` 失败，另一通过测试打印预期诊断，变异比较仍判 `KILLED`。要求绑定失败目标的诊断。
- 两项均经临时探针复现；Spec 原始输出见 [r1 摘要](review-r1-spec-probe-summary.json)与原始归档。Standards 探针已清理，未保留脚本，来源会话输出 chunk 为 `a33688`；不声称可由本目录独立复跑该原探针。

## r2

候选：[review-candidate-r2.json](review-candidate-r2.json)。新增两条回归先失败，修复后通过。

- 变异比较改为同一失败用例的 TAP `error`／Rust 捕获 panic，旧日志重比较为 `INVALID`，`killedBy=[]`；两轴未提出该项剩余问题。
- Standards 确认已报告的配置漂移反例闭合，直接复核范围无新发现。
- Spec 另复现同源 P2：入口 `prettier.config.mjs` 已暂存，但其导入的 `format-options.mjs` 未暂存改变，hook 仍 PASS。记录见 [r2 摘要](review-r2-import-probe-summary.json)与原始归档。

## r3

候选：[review-candidate-r3.json](review-candidate-r3.json)。暂存检查在配置加载前只接受自包含 JSON，拒绝可执行／转引配置及 plugins；当前仓库 JSON 配置可用，限制写入检查文档。另保留命中、配置导入与插件反例覆盖，临时 Git 测试 worker 清除父 hook 路由变量。

- Standards：18 文件和 HEAD 匹配；核对本地 Prettier `resolveConfigFile` 为查找入口，拒绝发生在加载之前。配置修复闭合，直接相关范围无新发现；RED、GREEN 与最终脚本产物哈希完整。
- Spec：18 文件匹配；原导入反例已拒绝、暂存树不变，当前复核范围无新增发现。回读最终脚本 36 项通过，复用此前变异结论。
- 两路均未重跑全量检查。最终代码／测试候选保持 r3；后续收尾仅更新当前状态和维护记录。
