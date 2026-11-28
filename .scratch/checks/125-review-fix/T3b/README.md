# T3b 证据说明

- `red`：两条 TEST_FAILED（普通失败没有「内容清理未完成」）。
- `invalid-green-fixture`：夹具用 DROP TABLE 触发外键失败，改为 RENAME 后重跑为 `green`。
