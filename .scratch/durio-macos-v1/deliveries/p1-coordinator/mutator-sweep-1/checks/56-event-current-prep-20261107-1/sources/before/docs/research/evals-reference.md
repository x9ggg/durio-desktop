# Agent／Coding Evals：评测契约决策参考

观察日期：2026-10-31。范围：支撑本地责任票 `.scratch/durio-macos-v1/issues/13-evals.md` 的契约讨论；本文不是产品决议、实现证明或评测结果。

版本边界：Anthropic《Demystifying evals for AI agents》页面标注发布于 2026-01-09；LangSmith 与 OpenAI 所引页面为观察日在线文档，未固定 SDK／平台发布版本。LangSmith 本地执行示例注明 `langsmith>=0.2.0`，不能据此推定所有当前接口的最低版本。未运行产品、真实模型或付费评测，未读取凭证。

## 八项可复用事实及其限制

### 1. 用例可编辑，但历史实验应引用确定的数据版本

**事实：** LangSmith 的 example 包含输入、可选参考输出和 metadata；参考输出只供 evaluator 使用，不传给被测应用。新增、修改或删除 example 都会创建 dataset version，历史版本只读，也可按版本取出用例执行。[Evaluation concepts](https://docs.langchain.com/langsmith/evaluation-concepts#examples)、[Manage datasets](https://docs.langchain.com/langsmith/manage-datasets#version-a-dataset)

**对 durio 的推论：** 用例身份、用例修订、数据集版本与当前编辑视图应分开。实验记录解析后的版本和所选子集；编辑预期结果不能回写旧成绩。评分规则、阈值也应有独立版本。**未知／待决：** 本票仍需确定版本保存格式、导入导出及删除后的缺口语义；外部平台的时间戳版本不是必须采用的方案。

### 2. 实验、试次与 durio Run 不能混称

**事实：** LangSmith 的 experiment 表示某个应用版本在 dataset 上的结果，包含逐用例输出、分数及执行 trace。Anthropic 将同一用例的一次尝试称为 trial。[Evaluation concepts](https://docs.langchain.com/langsmith/evaluation-concepts#experiment)、[Anthropic：evaluation structure](https://www.anthropic.com/research/demystifying-evals-for-ai-agents#the-structure-of-an-evaluation)

**对 durio 的推论：** 可讨论“实验 → 用例试次 → 实际执行及评分”的关联；实验不是术语表中的 Run，试次也不是 ModelRequest 的 Attempt。记录实际 Provider Binding、模型、Prompt、工具配置与预算，才能说明 A/B 究竟改了什么。**未知／待决：** 一次试次能否含多个 Run、人工介入如何归属，不由参考平台替本项目决定。

### 3. 轨迹和最终环境结果是不同评价对象

**事实：** Anthropic 区分 transcript 与 outcome；前者记录交互，后者是试次结束后的环境状态。它提醒过度规定工具调用顺序可能拒绝有效解法。[Anthropic：structure / grader design](https://www.anthropic.com/research/demystifying-evals-for-ai-agents)

**对 durio 的推论：** Coding 结果可检查产物、需求约束、测试与回归；过程可检查授权遵守、工具策略、沟通与消耗。每个评分项声明取证对象；最终回复声称完成不能替代实际产物。只有需求本身限定步骤时才把步骤作为硬条件。沿用 Trace 与项目 Verification 决议：Trace 完整、Verification 通过、eval 有效保持独立。

### 4. 确定性检查、模型评判与人工判断需要各自的适用边界

**事实：** OpenAI 官方评测建议指出 LLM judge 有位置与篇幅偏差，应有清晰 rubric，并以人工标注核对一致性；人工判断本身也有成本与意见分歧。[Evaluation best practices](https://developers.openai.com/api/docs/guides/evaluation-best-practices#llm-as-a-judge-and-model-graders)

**对 durio 的推论：** 能客观检查的条件优先确定性评分；开放质量按明确维度使用模型或人工，保留依据、评分者／模型及规则版本、分歧和无法判断。A/B 模型评判考虑盲化与顺序控制。**未知／待决：** 来源不提供适用于 durio 的通用 judge 可靠度、统一阈值或免校准保证；本票应确定哪些维度必须人工裁定。

### 5. 干净环境是试次独立性的条件之一，不保证逐字重现

**事实：** Anthropic 建议每个 trial 从干净环境开始；遗留文件、缓存和资源争用可导致相关失败，历史状态也可能虚增成绩。[Anthropic：stable environment](https://www.anthropic.com/research/demystifying-evals-for-ai-agents#going-from-zero-to-one-a-roadmap-to-great-evals-for-agents)

**对 durio 的推论：** 每次试次从选定项目快照建立独立可写副本，记录依赖、工具链、OS、服务 fixture、网络策略与资源限制；共享数据显式只读。Git Worktree 本身不足以证明全部隔离，外部服务和宿主配置还须纳入权限与安全决议的受控执行边界。**未知／待决：** 未做 macOS 实验；远端模型、动态网络及服务端更新不能据此承诺精确重现。应分别表达可重放材料、可重建环境及仍存在的随机／外部差异。

### 6. 低分、执行错误与评分器错误必须保留区别

**事实：** Anthropic 提醒评分器缺陷、harness 约束及任务歧义可造成伪失败。LangSmith 的官方重试示例使用 `error_handling='ignore'`，不记录出错运行再补跑失败用例。[Anthropic：grader design](https://www.anthropic.com/research/demystifying-evals-for-ai-agents)、[Retry failed runs](https://docs.langchain.com/langsmith/evaluate-with-retry)

**对 durio 的推论：** 后者不能直接照搬到本项目已决的来源／用量与失败历史契约。建议分开记录试次执行状态、评分状态和有效性：产物不满足标准是失败；评判未完成／证据不足是未判定；环境或评分契约破坏可判无效，并保留原因。已有效得到的其他维度不应因一个 grader 故障被抹去。重评旧产物与重新执行 Agent 分别建立记录；新 judge 调用照常授权、采集和计量。**待决：** 超时或预算耗尽何时属于能力失败、何时属于基础设施无效，须在运行前约定。

### 7. 重复试次与 A/B 均值不能替代不确定性说明

**事实：** LangSmith 的 repetitions 会重跑 target 和全部 evaluators；其比较视图可逐用例查看分数、回退、改进与 trace。Anthropic 区分至少一次成功的 `pass@k` 和全部成功的 `pass^k`。[Experiment configuration](https://docs.langchain.com/langsmith/experiment-configuration#repetitions)、[Compare experiment results](https://docs.langchain.com/langsmith/compare-experiment-results)、[Anthropic：non-determinism](https://www.anthropic.com/research/demystifying-evals-for-ai-agents#how-to-think-about-non-determinism-in-evaluations-for-agents)

**对 durio 的推论：** A/B 先固定数据版本、评分版本、可比环境与预算，按用例配对，保留各次结果、有效样本数、排除原因和分布。预算允许的重复次数预先声明，不能重跑到成功再只取最后一次。区分“重跑 Agent”与“反复评分同一产物”，后者不能增加 Agent 成功率样本量。**未知／待决：** 本次资料未建立适用于本票的样本量、置信区间算法或显著性门槛；应按度量、用例相关性及采样设计另定。样本少时可展示描述性差异，不能自动宣称稳定提升。

### 8. 本地执行、离线数据与缓存重放不是同一个概念

**事实：** LangSmith 把在预先整理 dataset 上评测称为 offline evaluation；这不表示断网。Python SDK 的 `upload_results=False` 可不上传实验结果和 trace，但仍执行 target 与 evaluator。缓存选项则会复用相同 API 调用的结果。[Evaluation concepts](https://docs.langchain.com/langsmith/evaluation-concepts#offline-evaluations)、[Run locally](https://docs.langchain.com/langsmith/local)、[Experiment configuration](https://docs.langchain.com/langsmith/experiment-configuration#caching)

**对 durio 的推论：** 界面应明确“引用既有证据”“确定性重评分／重放”“发起新的 Agent 或 judge 模型调用”。不上传评测平台不代表不发模型请求；完整响应结果缓存／录制回放命中不能宣称新增独立试次；服务商 Prompt cache 命中但实际重新生成回复仍是新的真实调用，不能与结果回放混同。上述实践不要求 durio 采用 LangSmith、OpenAI Evals API 或云托管。平台选择与数据出境授权仍属独立决策。

## 可供 Evals 讨论裁定的最小集合

- 评价对象与粒度：结果、过程、效率分别怎样呈现；是否以固定被测配置为实验单位。
- 资产与重现：用例／数据集／评分版本、快照清单、隔离和无法重现部分。
- 有效性：失败／未判定／无效及部分评分，重试／重评与历史保留。
- 比较：预算与重复计划、配对资格、排除口径及“证据不足”的呈现。

这些建议须由 Evals 的 HITL 决策确认；未改变既定 Trace 授权及用量契约、项目 Verification 证据边界，也未替代权限与安全契约的执行隔离验收。
