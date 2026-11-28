# S-1 证据说明

- `red`：宿主三条用例 TEST_FAILED（结果因副本删除失败丢失、读不出副本目录整次报错、未勾选副本没有「保留」结局）。`invalid-red-compile`：host.rs 调用点漏改导致的编译失败，保留不计。
- `ui-red`：只对「每份副本的结局」一条有效；同目录里 copyChoice 一条是漏导入的 ReferenceError，不算 RED。`ui-red-2` 是 copyChoice 的有效 RED（桩返回空选择）。`invalid-green-missing-import` 同一漏导入。
