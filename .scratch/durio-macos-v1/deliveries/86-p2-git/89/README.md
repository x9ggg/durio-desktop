# 89：编辑器冲突块交付

范围：票 89；父规格 86 的接缝 ③、P2 Git 场景 11 的块级动作部分。实现者 `implement_89_a1`，未承担 merger、独立 reviewer 或原生验收角色。

## 分支与检查

- 分支：`ticket/89-editor-conflict-blocks`。
- 起点：`101da0f850f949f5bc1675b004601ffe99eb067e`；创建 worktree 后祖先核对通过。
- 产品提交：`6b8cec79b213495b6009cf2ccea21351de724c65`。
- 测试失败路径清理提交：`2a9c3cab22bd92a15aeb0521354e233149135060`，只增加测试清理，不改产品实现。
- 原始证据根：`/Users/nineofour/Durio-artifacts/p2-git-86/89/`。不依赖待清理 worktree 中的 ignored 文件；完整性清单见本目录 `ARTIFACTS.json`。
- 最终聚焦检查：`focused-green-teardown/receipt.json`，30/30 PASS。完整 `pnpm check` 由现有 pre-commit 执行，结果见下方最终登记。
- `crap-all-changed-final.txt`、`crap-all-changed.edn`、`lcov-final.info`：crapper `--threshold 9.99` 通过；包含产品、测试辅助函数及 Monaco fixture 的全部本次变更函数 <10，最高为 `blocksFrom` 的 7。呈现 JSX 没有运行覆盖；其 CRAP 仍按 0% 覆盖真实计算（最高 6），没有伪报覆盖。Node 覆盖采集显式使用 `--test-coverage-include='apps/desktop/src/**' --test-coverage-exclude='**/node_modules/**'`，避免默认测试文件排除使辅助函数虚报 0%。
- `dryer-all-changed.txt`、`dryer-all-changed.edn`：上述同一范围、阈值 0.8，无重复候选。

## 行为与逐项验收

| 票 89 条目                               | 自动证据与实现落点                                                                                                                                                    | 结论                       |
| ---------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| 标准／diff3 块识别并区分当前、传入侧高亮 | `conflictView.test.ts` 的 `text buffers expose both sides…` 与 `conflict highlights identify…`；`conflictHighlights` 返回两侧范围及标签，Monaco 装饰与 CSS 使用该输出 | 通过（接缝 ③）             |
| 上一处／下一处与数量                     | `previous and next conflict navigation…`；`conflict navigation and counts follow…` 验证改文、切标签与无模型时数量和光标目标                                           | 通过                       |
| 每块三种动作只去掉该块标记               | `each block action keeps…`：第二块取舍保留第一块和块外内容，diff3 祖先不进入结果                                                                                      | 通过                       |
| 可撤销、未保存、不直接写盘               | `conflict choices edit the live buffer…`：三种动作逐一改变真实 Binding 的缓冲快照、令真实 Editor 控制器为 dirty、宿主保存请求为空，undo 恢复原文及保存修订            | 通过（适配器夹具边界如下） |
| 不完整／嵌套异常片段不操作               | `malformed and nested fragments…`：孤立、缺失、重复、错序、嵌套、长度不匹配与错误分隔符标签均无块；动作再次解析并核对原文                                             | 通过                       |
| 回答是否仍含冲突标记                     | `conflictView(text).hasMarkers` 对残留标记为 true，对普通源码／缩进／短运算符为 false；只读视图也保留提示                                                             | 通过                       |
| 不依赖 Repository                        | 纯函数输入仅为文本；独立临时内存编辑器 fixture 没有 Git 状态。CRLF、空侧、UTF-16 偏移、末行无换行与更长标记均有覆盖                                                   | 通过                       |

边界回归：`obsolete conflict choices…` 拒绝其他标签、代数、修订和已损坏块；`conflict choices respect…` 保留只读、宿主在途写入、退出冻结；`late host write completion…` 证明编辑器卸载后迟到宿主回包仍释放保护，且不复活呈现。

本票沿用既有 `monacoBinding.test.ts`、`fixtures/monacoBinding.fixture.ts` 测试方式：只替换浏览器 Monaco 外部依赖，执行真实 `MonacoBinding` 与 `followEditor`。新增断言观察缓冲字节、未保存状态、光标目的地、宿主是否收到保存内容及卸载后的保护状态，没有把 mock 方法调用次数或内部对象结构作为冲突块验收。高亮语义、解析、导航与替换结果均在既有前端纯视图接缝测试。夹具的 undo 模拟 Monaco 的模型修订／撤销契约；实际 WebView 的键盘撤销与颜色视觉效果未走原生验收，不冒充原生通过。

## RED → GREEN

所有目录均相对上述持久证据根；有效 RED 是实现前的断言失败，非编译／超时／零命中。

| 切片                               | 有效 RED                                   | GREEN                                               |
| ---------------------------------- | ------------------------------------------ | --------------------------------------------------- |
| 块识别、diff3、异常片段、CRLF      | `recognition-red-2/`、`recognition-red-3/` | `recognition-green/`                                |
| 三种取舍与循环导航                 | `actions-red/`                             | `actions-green/`                                    |
| 普通缓冲编辑／未保存／不落盘／撤销 | `binding-red/`                             | `binding-green/`；后续统一 `focused-green-final-2/` |
| 两侧高亮范围与标签投影             | `highlight-red/`                           | `highlight-green/`                                  |

`recognition-red/` 因运行时初次放错目录而 ENOENT，保留但不计 RED。`product-commit/` 的 TS2769 来自新增测试的等待类型，已修正；也不当作 RED 或通过证据。

## 变异与原始输出

- 工具实跑：`mutator-view-final.txt`／`.edn`，40 点中 38 KILLED、2 SURVIVED；新增接线选择 14 点，原 `mutator-binding-verified.txt` 标签还需以下独立对照审计；49 无效项修复后由 `mutator-teardown-verified.txt` 重跑 line 182 一点，`mutator-binding-class-verified.edn` 保存组合结果。工具报告总 sites 44 包括同文件未选中的旧函数站点，**实际选择为 14 点**，不声称旧函数 44 点都已运行。
- 两个存活均在 `adjacentConflict`：`find`／`findLast` 返回 `ConflictBlock` 对象或 undefined，永不返回 0、空串、false；对象均 truthy，因此 `??` 与 `||` 的回退完全等价。修正路径后的同环境实跑也均 PASS；原始逐次输出在 `mutation-raw/`。
- 首轮 `mutator-view-1.txt` 和 `mutator-diagnostic.txt` 含 Monaco fixture 双实例假阳性，明确剔除。复现、前提、修正见 [行动日志](ACTIONS.md)。`mutator-path-confirmation.txt` 对照表明真实导航变异失败而等价变异存活。
- 独立对照：`replay-2/` 使用私有源码副本与项目 `runEvidence`／`compareMutation`，对工具实际识别的修改逐一重放；并补充工具没有操作符站点的当前侧、传入侧、高亮侧和遗漏普通编辑变异。每次保存源码 SHA-256、测试 stdout/stderr、receipt 与 compare 报告。
- `replay-2/49-report.json` 明确为 TIMEOUT／INVALID：变异触发前置断言后，新增卸载测试缺少失败路径清理，影响后续 bulk-edit 测试。这不是有效 KILLED。补上始终释放 pending／unmount 的 `t.after` 后，`teardown-replay/report.json` 确认为 KILLED：基线 PASS、原定的只读保护与卸载用例断言失败、正常结束。早先 55 个有效 KILLED 与 2 个等价存活保留，测试的原有断言与产品源文件均未变化。
- 最终 `mutation-conclusions.json`：**56 KILLED、2 等价 SURVIVED、0 未解决**。其中 54 个工具发现站点、4 个手工补充站点；历史 INVALID 留在原路径，不改写成成功。两处等价证明直接对应 `replay-2/03-report.json`、`06-report.json` 的同环境实际 PASS。

| 原始 RED 切片        | 绑定的变异范围                                                          | 有效结论              |
| -------------------- | ----------------------------------------------------------------------- | --------------------- |
| recognition-red-2／3 | markersIn、blockFrom、blocksFrom、conflictView 的 27 点                 | 27 KILLED             |
| actions-red          | conflictEdit 5 点、adjacentConflict 8 点、两侧映射补充 55／56           | 13 KILLED、2 等价存活 |
| binding-red          | 新接线 14 点（49 用 teardown-replay 取代无效结果）、遗漏普通编辑补充 58 | 15 KILLED             |
| highlight-red        | 两侧高亮投影补充 57（工具无操作符站点）                                 | 1 KILLED              |

## 自主裁定与限制

- 上一处／下一处以当前光标为起点循环导航；到末尾回首块，到首块回末块。
- 识别行首完整的标准七字符 Git 标记，也兼容长度一致的更长标记；缩进文本、少于七字符的运算符不猜成冲突。没有读取仓库配置来猜测短标记。嵌套区域整体拒绝；残留标记告警独立于完整块数量。
- 「两者都保留」按当前侧后接传入侧，保留各侧既有行尾；diff3 共同祖先只用于识别，不写入结果。
- 动作重新核对缓冲代数、修订、当前标签、只读／写保护与块原文；改变仍经普通 Monaco undo 栈、既有 dirty／草稿流程，只有用户保存才写工作文件。
- 未做原生 UI 验收、真实 Provider、Keychain／TCC／签名身份操作；未推送、未写 GitHub、未合 main；未修改 86、41 正文、P2 场景／结果及共享 README／SYNC。本票证据只证明场景 11 的块级动作切片，不宣称整个 P2 Git 行通过。

## 最终登记

产品提交的完整 `pnpm check` 原始结果为 PASS：desktop 442、gateway 48、scripts 145；Rust 1131 passed、0 failed、26 ignored（既有手动／子进程辅助用例）。`product-commit-2/receipt.json` 是外层 `git commit` 的执行记录，因预期的 HEAD 变化而标 SOURCE_CHANGED，不能当作 PASS receipt；原始 hook 输出明确 PASS，85 个输入 SHA-256 前后相同且全部匹配提交内容，详见 `product-check-provenance.json`。协调者确认复用这次检查，不为调整 receipt 再跑一遍；后续测试失败路径修正的提交仍执行原有 hook。

测试清理提交 `2a9c3cab22bd92a15aeb0521354e233149135060` 的既有 hook 再次完整 PASS，计数同上；`test-cleanup-commit.log` 保留原始输出，`test-cleanup-check-provenance.json` 核对 85 个输入均与该提交字节一致。后续归档提交只改变本票与本目录，不改变这些被测字节。最终聚焦 GREEN 30/30、CRAP <10、dryer 无 >=0.8 重复、变异 56 KILLED／2 等价存活均成立。

本票交给 merger：先按 SESSION 把当前集成分支合入票分支并跑受影响检查，再并入集成分支。票 89 保持 open；技术关闭及共享 README／SYNC 由 merger 执行。没有原生验收、推送或 main 合并。

证据回读只需持久目录中的普通文件及本目录哈希清单。重放工具脚本时可从保留分支重建同名 worktree、按锁文件安装依赖；外部源码副本中的 node_modules symlink 只是运行时便利，不属于证据原件。

## 集成后登记

2026-11-14：fresh merger 已完成本地集成、两侧稳定 HEAD 聚焦 GREEN 各 30/30、证据审计与 worktree 正常回收；89 技术关闭，待用户接受。完整身份、复用检查的依据、额外保全原件及限制见 [MERGER.md](MERGER.md)。上述「交给 merger／保持 open」是实现者交回时的历史状态。
