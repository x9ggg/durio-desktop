# 54：与原报告的对应

| 当前1d17fb81位置 | 原81edd161同文行 | 原mutator-rust-after-tests.txt | 本次完整批次 |
| --- | --- | --- | --- |
| toolchain.rs:167 ||→&& | 163（控制区相互包含） | 第12行KILLED | SURVIVED，155测试通过 |
| toolchain.rs:419 true→false | 390（kill_on_drop） | 第24行KILLED | SURVIVED，155测试通过 |

对应通过固定Git源码的唯一同文行核对。原输出在deliveries/54-register-toolchain/checks/，另一个mutator-rust-fda4e8d0.txt也记录同样两个KILLED。

两次运行绑定不同提交及测试范围；本次还显式排除了后来加入的fork风暴夹具。以上证明旧的“全部KILLED”不能直接作为当前候选通过依据，不单凭标签差异追溯断言旧运行究竟因何非零退出。本次保留逐次原输出：155-test有效基线和每个变异的实际退出、精确diff与输出哈希。
