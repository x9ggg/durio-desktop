首次脚本运行失败：以 ast.literal_eval 解析 Rust 的多行常规字符串，Python 报 SyntaxError: unterminated string literal。此时仅创建空 synthetic-migrations/，未建数据库或运行迁移；不是产品迁移失败证据。修正使用 JSON 字符串解析并在新目录 synthetic-migrations-2/ 重新运行。
