# 最终组合的受影响独立复审（2026-11-08）

固定产品 `1baa4951d3635974d9b87b359541f97ab0001755`，tree `5ec283fefa06242c1d7239a53e52bf5bf5e23cd4`，基线 `ccf3f654d9e9550afb3add8f421b937724541e2b`。两名 fresh gpt-6.1-sol max reviewer 独立只读同一 77 个产品路径；没有新增测试、构建或原生操作。原始报告逐字节保存，来源和摘要见 [source-audit.json](source-audit.json)。

[Spec](spec.md)有 4 项确定缺陷，最高 P1；[Standards](standards.md)有 4 项契约违背，最高 P1，另 1 项可选 Duplicated Code，不作为阻塞。测试通过不覆盖这八个缺失条件。

| 修复组 | 当前缺口 | 执行状态 |
| --- | --- | --- |
| 51／53／61 | Save As 未仲裁真实目标；监督器握手期间正常保存后仍封存早期基线 | [部分修复已本地整合](../../../integrations/51-53-61-save-as-target-2026-11-08/README.md)，产品 `453b7826`。受影响 Spec 复审仍有跨目标另存空占位进入全 Workspace 基线的 P1，fresh `repair53_publication_capture` 静态准备。 |
| 69／70 | 实质端点变化后旧 Run 错用新秘密；配置保存与轮换交错及旧已知秘密检查遗漏 | [已本地整合](../../../integrations/69-70-credential-purpose-2026-11-08/README.md)，产品 `c1d5e72d`，保留五项业务 RED 及同轮 GREEN，待受影响独立复审。 |
| 62 | 重命名只核目标、遗漏源的观察身份和版本 | fresh `repair62_rename_pair` 已静态就绪，等最终组合验证。 |
| 74 | 隔离控制入口失败未降级；实际入包映射未验证；运行中七天旧归档不清 | fresh `repair74_degrade_package_retention` 以 `c1d5e72d` 为底验证，持有串行窗口。已有 Stage RED／GREEN 和两项 Host RED。 |

可选 relay 复制整理不纳入本轮修复。保留所有旧失败和适用检查，只补真实缺陷及必要门槛；质量尽量同次采集。修复完成后仅更新受影响复审，不从零重做已适用部分。

原生脚本仍在构建前准备；未冻结、构建或启动最终 App，没有 seed 或真实 Provider／Keychain／签名／TCC 动作。待修复后的最终组合再做同一次必要原生核验，避免为已知失效候选重复打包。47／76 的用户接受与关闭边界不变。
