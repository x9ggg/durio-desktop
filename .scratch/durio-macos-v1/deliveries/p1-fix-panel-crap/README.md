# P1 面板组件 CRAP 修复（票 54、票 69）

协调者扫描（`deliveries/p1-coordinator/metrics-sweep-1/crapper-ts.txt`，全部前端测试的 c8 覆盖、组件纳入）发现：

| 票 | 函数 | 修复前 | 修复后 |
| -- | ---- | ------ | ------ |
| 54 | `ToolchainPanel` | CC 7／0% → 56 | CC 2／0% → 6 |
| 54 | `Discovery` | CC 3／0% → 12 | CC 2／0% → 6 |
| 69 | `ModelServicePanel` | CC 10／0% → 110 | CC 2／0% → 6 |
| 69 | `Current` | CC 5／0% → 30 | CC 2／0% → 6 |

`GatewayPanel`（票 43 限定缺口）不在本次范围。

分支 `codex/p1-fix-panel-crap`，基线 `f5f9bd17`。代码提交：

- `f5f7d68b` refactor(ui)：ToolchainPanel 按纯函数视图渲染
- `a054d1e8` refactor(ui)：ModelServicePanel 按纯函数视图渲染

## 做法（重构，可见行为、文案与协议不变）

`.tsx` 不在 `node --test` 的覆盖范围内，组件里的分支一律 0% 覆盖，只能靠「组件去分支」（票 49 `workbenchPanel`、票 50 `editorView` 的做法）：判断移入已测试的纯函数，组件只按结果渲染，每个组件至多一个分支。

- `workspaceView.noticeView(notice)`：Notice → 文本与颜色类的唯一位置；`workbenchPanel` 与两个新面板函数共用，两个组件里各自的 `TEXT` 颜色表删除。
- `toolchainView.toolchainPanel(state)`：发现按钮文字与禁用、提示、是否显示发现结果；私有 `discoveryView`：登录 shell 探测行、确认按钮是否可用及缺什么。
- `modelServiceView.modelServicePanel(state)`：读到设置前不显示当前设置与表单；私有 `currentView`：选用行、已保存修订行、命名凭证行（无保存时引用名为空）、待生效说明；表单的草稿、钥匙串 service、保存按钮文字与禁用、提示。
- 组件：`ToolchainPanel` 只保留「读取中／已登记」一个分支；`Discovery` 无发现时不渲染；不能登记列表移入 `Unusable`。`ModelServicePanel` 只保留「读取中／当前设置」一个分支；表单移入 `SettingsForm`（无表单时不渲染）；`Current` 只渲染给定的行；密码框由 `FIELDS` 每项的 `type` 决定，不再用三元。渲染出的 DOM 与修复前相同（唯一差别是空提示由 `undefined` 变为空字符串，`empty:hidden` 下同样不占位，与票 49 一致）。

## 证据（`checks/`）

| 文件 | 内容 |
| ---- | ---- |
| `c8-before.txt`／`crapper-before.txt` | 基线代码上全部前端测试 152 项通过；crapper 复现扫描的四个超标函数 |
| `c8-after.txt`／`crapper-after.txt` | 改后 157 项通过；改动文件（两个组件、三个视图模块）全部函数 CRAP ≤ 9（最高为未改动的 `followToolchain`／`workspaceView.problemText` 9.0） |
| `dryer-before.txt`／`dryer-after.txt` | 阈值 0.8，前后同为 5 对、行号一致，均为既有 switch 文案函数（未改动），新增代码无重复 |
| `mutator-ts.txt` | 新增行：`?.`→`.`、`delete !`、`&&`→`\|\|`、`\|\|`→`&&`、`!==`→`===` 全部 KILLED；存活 4 处均为 `??`→`\|\|` 等价变异（左侧为 `undefined` 或非空字符串／非空 Tone 时两者结果相同：`noticeView` 两处、`discoveryView` 的 `missing ?? ''`、`currentView` 的 `credentialName ?? ''`——空引用名在两种写法下都得到 `''`） |
| `manual-mutants.py`／`manual-mutants.txt`／`manual-mutants-after-fix.txt` | mutator 不变异三元与字段值，手工 18 个变异：首轮 `selection` 透传改为 `[]` 存活（测试只看了空选择）→ 补断言后 18/18 KILLED |
| `pre-commit-toolchain-attempt1-no-cargo-on-path.txt` | 第一次提交：hook 的 shell 找不到 `cargo`（未 `source ~/.cargo/env`），exit 127，未提交；原样保留 |
| `pre-commit-toolchain.txt`／`pre-commit-model-service.txt` | 两次提交的 pre-commit `pnpm check` PASS（输入分别为 `f5f7d68b`、`a054d1e8` 的暂存树；后者即最终代码） |

钉住行为：组件不能在 `node --test` 中运行，无法在旧代码上直接跑钉住测试。新增 5 个视图测试（`toolchainView.test.ts` 2 个、`modelServiceView.test.ts` 3 个）按旧组件表达式逐项写出期望（文案取自原 JSX），在新导出出现前以「缺少导出」失败（不计 RED，重构不需要 RED）；行为不变由这些测试、上面的变异结论与下面的原生冒烟共同证明。

## 原生冒烟（`screenshots/`、`desktop/`）

最终提交 `a054d1e8` 上，用票 50 `desktop-check.sh`（`seed`／`build`／`launch`）在会话 scratchpad 的隔离 HOME 中启动 custom-protocol debug 宿主，cmux-cua 驱动：

- `pc-01`：模型服务面板首次读取（未配置、已保存的设置、未设置、表单与说明）——与票 69 `69-01` 相同。
- `pc-02`：发现工具链后：探测行（绿）、三个候选、确认按钮禁用并显示「请选择一个 Node。」。
- `pc-03`：选 Node＋pnpm 后确认按钮可用、缺项文字消失。
- `pc-04`：确认登记后：发现结果收起、已登记与受限执行依据、绿色「已登记所选工具链。」（只写入隔离数据区）。
- `pc-05`：地址填 `http://example.com/v1` 保存：红色「没有保存：地址：只接受 https 地址；http 只用于本机回环地址」，草稿保留——与票 69 `69-02` 相同。宿主在校验阶段拒绝，未读写钥匙串。
- `pc-06`：凭证框输入合成字符串显示为掩码（`type=password`），未保存。
- `desktop/seed-and-build.txt`、`desktop/app.log`（4 行，无凭证内容）。

未读写真实 Keychain、未调用模型、未推送或写 GitHub。

## 合并记录

### merge-1（2026-11-03）

- 把集成分支 `codex/p1-remaining`（`0faae82f`，含 Gateway 日志 flush 修复、票 53／55 原生补证及关闭 53／55、认领 56 的 docs 提交）以 `--no-ff` 并入本分支 `bf6209c5`，合并提交 `a9e7a76`。
- 无文本冲突：自基线 `f5f9bd17` 起集成分支唯一的产品改动是 `apps/desktop/src-tauri/src/gateway.rs`，本分支未涉及；本修复不涉及迁移与协议。票 54／69 的评论追加与 README／SYNC 改动各自独立合入，README／SYNC 取集成分支原样。
- 合并后定向检查：`pnpm -r typecheck` PASS；`apps/desktop` node 测试 157/157 通过；`cargo test -p durio-desktop gateway::` 25 passed。
- 合并提交的 pre-commit `pnpm check`：`checks/merge-1/pre-commit.txt`，`{"status":"PASS",…,"exitCode":0}`（cargo desktop 339 通过／9 忽略，desktop 157、gateway 24、fixtures 36）。
