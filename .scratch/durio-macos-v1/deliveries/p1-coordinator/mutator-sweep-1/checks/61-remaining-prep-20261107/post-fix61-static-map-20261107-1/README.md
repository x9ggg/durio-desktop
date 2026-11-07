# fix61 后的最小静态重映射

状态：**等待验证后合入INT的最终产品pin；未seal、未运行**。只读fix61指定七文件及 `normal-code-candidate-1.json`／`actual-mutator-audit-2.json`，未改INT或fix树、未复制运行时或整树档案、未访问shared target／真实default.dev、未加载native/tree-sitter parser。

[source-map.pending.json](source-map.pending.json) 保存原extension20行：**19 active未测＋旧r29 retired（非K）**。七文件working/index SHA与冻结清单一致；普通字节定位器在旧归档全部20函数SHA上交叉匹配，未使用语法解析／编译替代运行结论。`pause.rs`不在允许读取的七文件内，因此只比对fix的HEAD/index Git blob与本树751归档blob相同；字节来自本树原件，没有读取fix当前该文件。

旧r29的 `buffer_gate -> refuse_for_gap(&key.0,...)` caller已删，改调现有 `not_started_for_gap`；不能把新helper scope K填回旧r29。r28的 `before_overwrite(...Some(&key.0)...)` 仍存在，但所在buffer_gate函数SHA改变。其余原位点在实际候选中均可定位，未因行／文件SHA移动冒充已测。当前product映射发生在measurement观察之前；正式worker注入观察后必须重算字节和函数SHA。

[shared-helper-scope.pending.json](shared-helper-scope.pending.json) 单列既有57共享 `not_started_for_gap(key.0→key.1)`。函数体与751逐字节相同，SHA `41cd49a20f3edc9a342032319ecc5fe3dcb9b9e0351279ea4e845d5994361861`。本次是同1个site的新增gate scope：此前1site／2scopes＋此次1site／1scope＝**仍1site，共3scopes**。K归属采用root已确认的actual audit2，未重复审读／重跑其CLI；不外推到其他caller。

[accounting.pending.json](accounting.pending.json) 保留root确认的原62台账口径：32原位点K、3 retired、21 Fx（61十九＋55二）、probe1、既有4 compile INVALID、m11历史timeout1，合计62。rm56／rm57只是本包仍未编译的Fx候选，不提前挪入既有4个INVALID；本轮没有新增任何原位点K。

[rebind-plan.pending.json](rebind-plan.pending.json) 和 [remap_minimal.py](remap_minimal.py) 是可复用的最小模板。正式重绑只保留11个active FQN组，19位点共享各组仍适用的baseline；恢复每点源字节后可引用同key的有效baseline／restored PASS，不机械每点重跑。FQN、argv、实际source/input/mode、fixture、环境、cwd、runtime解析、compiler/binary及资源任一不再适用，就需相应新检查。旧F2真实RED不能充当PASS；native fix的不同FQN GREEN／helper K保留原身份，仅可作为显式已验证契约前置，不能悄悄改名为extension baseline。

现有017b／751绑定、真实F2 RED、gzip与日志全部保留。仍沿用合成HTTPS／home、自然FIFO／lane释放和正常产品收束、精确PID/start审计；原controller逐PID TERM规则不加码，任何介入／timeout／编译或资源失败均INVALID，不作K。完整动作见 [LOG](LOG.md)。
