# 票 63 质量测量

- LLVM 只对 `durio-desktop` 的 Rust 测试目标插桩，复用其余依赖。首个产品提交的[插桩构建](checks/coverage-build-2/receipt.json)及[真实入口覆盖](checks/coverage/receipt.json)通过 116 项，6 个既有用例 ignored。保留可执行文件、合并 profile、LCOV 的 SHA。共享 target 的二进制会被后续合法构建复用。
- [Crapper 原始输出](checks/crapper-final.txt)包含受影响文件里的既有函数。按快进前后相同的产品 WIP，在 AST 中用同一限定名及函数文本与 INT 比较，定位[新增或变化的 56 个生产函数](checks/crapper-changed.json)。全部 < 10，最高为 `restore::publish` 9.2362。
- [Dryer](checks/dryer-final.txt) 以 0.8 筛查受影响生产文件。唯一 1.00 候选为既有 `process_recoveries`／`review_batches` 查询包装，两段均未改。
- Mutator 识别 AST 位置并使用工具的替换逻辑，在本独立工作树逐项施加源变异。测试计划、Git HEAD 和受检输入相同，项目 `check:evidence` 按每个独立断言比较原件。两项均命中预期失效。运行后恢复源码并逐字核对。

| 位点 | 原始比较 | 行为断言 |
| --- | --- | --- |
| `bind_parent` 的父目录身份判断 `!=` → `==` | [KILLED](checks/mutation-parent-result.json) | 预检后变成普通替换目录，子项写入了该目录 |
| `confirmed_version` 的对象身份组合 `&&` → `\|\|` | [KILLED](checks/mutation-identity-result.json) | 同字节文件、同目标链接和同名空目录被删 |

本次变异测量为以上两个关键位点。初始 10 项 RED 和追加父依赖 RED 独立保留，历次全轮变异结果按其原候选适用范围保留。

## 只查找权限的兼容修复

兼容用例的[独立 RED](checks/search-red/receipt.json)复现合法目录上的结算捕获失败。切换祖先描述符到 O_SEARCH 后，[11 项 GREEN](checks/search-green/receipt.json)含原有 no-follow、同名对象和 CleanOnly 回归。最终 [LLVM 插桩](checks/search-coverage/receipt.json) 117 项通过、6 ignored。重新量测的[变化生产函数](checks/crapper-search-changed.json)共 56 个，全部 < 10，最高 `publish` 9.2362。最终 [Dryer](checks/dryer-search-final.txt)仍只列原样查询包装。上表两份精确变异回执属于 `3e3bddc0` 首个产品提交。O_SEARCH 追加行为由上述 RED／GREEN 和最终插桩输入单独绑定。
