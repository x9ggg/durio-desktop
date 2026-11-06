# 75 定向预审

候选 `5f48b50fc7c59b00c722a27407930c65f76bc388`，基线 `056f99be1e29767496b22c08879745ef75cf81c5`。独立上下文使用 code-review，Standards／Spec 同轮审查；范围仅价格、汇率、估算及入口，不是 P1 最终双轴评审。所有源码来自 `git show SHA:path`；未读取活动工作区作为候选。

**Standards：PASS（本范围未确认硬性违反）。** 未提出可选重构建议。旧 `checks/crapper-rust-4.txt:1–13` 只以 `prices:: store::` 子集生成覆盖，`Host::start` 的 24.8 不能冒充当前完整检查结果。候选 `host.rs` 与 `0c7be74b` 相同，相对本票基线仅接入 `Prices`；现有材料不足以认证当前全套 CRAP，但不足不算新违规。未重复报告 68／71 已另修项。

**Spec：FAIL，1 个可证缺陷 [P1]——价格作用范围使用显示名称，串用不同服务的价格。**

依据：票 15 `issues/15-model-services.md:67` 要求稳定身份，明确相同昵称不合并历史；`:188` 要求删除／重命名不改旧身份。用户裁定 `deliveries/75-usage-cost-and-results/design-question.md:53–55` 要求按「服务 + 实际 model ID + 协议」计价。

实际链路：`PriceBookPanel.tsx:21` 输入服务名称；`prices.rs:34`、`store/prices.rs:36–38` 按名称保存及编号；`costView.ts:47–49` 只比较名称、model ID、协议。`run_manager.rs:853–859` 将 label 作为 modelService，尽管 `store/model_settings.rs:14–29` 已为删除重建配置产生不同 service_id。因此服务 B 没有自己的规则时仍套用同名服务 A 的价格；同一服务改名则丢失价格匹配。请求与 Task 均走这个匹配入口（`RunsPanel.tsx:464–469`、`usageView.ts:33`）。需让录入、持久化与实际绑定共用稳定服务身份，名称仅作展示。

**证据与限制：** `review75-repro/repro.mjs` 直接调用固定候选纯函数：不同 serviceId／端点／修订的 A、B 都得到 A 的 v1 USD 0.0025；同一身份改名得到未知。原有 `costView.test.ts`／`priceBookView.test.ts` 10/10 通过。脚本、源哈希、命令及原始结果保存在同目录的 manifest／receipt／stdout／stderr。版本选择、换算并列和缺失表达未发现其他确证缺陷。以上是合成纯函数证据；未运行 Rust 保存／删除、GUI、默认 appdata、模型、Keychain、签名、TCC、remote 或 fullhook，未写仓库。

日志：固定 blobs → 核对裁定和实际绑定／存储 → 复用质量记录 → 运行纯测并复现 → 本报告。缺陷结论高置信；原生验收和当前全量指标不在此结论内。

合计：Standards 硬性违反 0／可选建议 0；Spec 缺陷 1，最高为 P1 服务身份串价。
