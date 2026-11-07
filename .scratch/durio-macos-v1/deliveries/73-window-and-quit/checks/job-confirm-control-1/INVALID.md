# Fixture compile INVALID

首次artifact list自然101/COMMAND_FAILED，实际compiler-message为kept_service提取后的三个跨行fx引用未改self（E0599/E0609）。stdout JSON中原始rendered诊断、stderr、receipt与173输入前后哈希原样保留。没有完成新名list资格、没有执行测试，更不是业务RED；先前已通过生产候选不受该测试提取编译错误追认影响。

新目录仅修三个fixture标识符，不改生产或业务oracle；见host-job-confirm-control-2/fixture-compile-fix.diff。
