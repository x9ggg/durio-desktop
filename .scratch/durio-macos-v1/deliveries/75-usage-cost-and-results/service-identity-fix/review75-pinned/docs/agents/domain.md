# Domain docs

## 布局与读取规则

采用 single-context：
- 根目录 GLOSSARY.md：领域术语。
- docs/adr/：架构决策记录。

探索代码前读取已有术语表，以及与当前工作相关的 ADR。
文件不存在时直接继续；由 domain-modeling 在术语或决策明确后按需创建。

## 使用规则

Issue、设计建议、测试名称等使用术语表中的统一名称。
发现术语缺口时，交由 domain-modeling 梳理。
建议与已有 ADR 冲突时，明确指出对应 ADR 和重新讨论的理由。
