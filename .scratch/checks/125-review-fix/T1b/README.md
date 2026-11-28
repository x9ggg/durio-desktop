# T1b 证据说明

- `red`：宿主 TEST_FAILED（清理把资源整列置为 []，keeps 读成 false）；`ui-red`：界面只显示「内容已清理」，丢了资源的 action。
- `invalid-green-t1-fixture`：T1 用例里的资源 JSON 不是真实形状，T1b 改为逐项解析后读不出；改成真实形状后重跑为 `green`。
