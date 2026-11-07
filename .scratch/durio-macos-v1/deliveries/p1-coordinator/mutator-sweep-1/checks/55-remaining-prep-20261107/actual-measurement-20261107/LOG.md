# 实际测量动作记录

1. 从 clean `1927b9d4`、原 bound4/controller v2 开始，接受 root 的唯一 Rust lease `root-55-a66-a79-v2-20261107-1`。未改 INT。
2. 只读 source/runtime/tools/env/进程占用前检；首 helper 错把普通 binary SHA 前缀当 basename，保留 PREFLIGHT_INCOMPLETE，未启动 Cargo。补查实际布局、完整 SHA 和 61 正常构建来源后完整前检通过。
3. APFS 保存原普通 binary/.d/fingerprints，仅使必要普通 test compiler hash 失效；COV、libs、对象和其他 target 均保留。保存 false metadata，再封定 group1。
4. bound4/a66 baseline 实际 COMPILE_ERROR：fixture 缺 SendSeam import；v2 正常 exit101、signals0，无测试/fixture/artifact。审计 INVALID；停止该组，保存后验无占用与原字节。没有继续同组 mutant。
5. root 授权仅加显式 import。使用同一私有 worker/runtime，在全新 bound5 保存旧 group metadata 和 bound4 全文件 SHA；新 source manifest 只变该 fixture，一行差异。不重克隆、不改产品/业务断言/controller。
6. bound5 false 静态核对与默认拒绝125通过。fresh 4GiB资源/实际版本/source293/runtime22000/595links/tools/env/无active guard通过后封定 group2，六阶段中 binding/auth SHA 恒定。
7. approved-run baseline PASS；逐字节应用 a66；实际 same-target 业务失败与资源审计 VALID；恢复原字节/touch；restored PASS，bin SHA 同 baseline；项目 compare KILLED。每阶段绑定实际 Cargo own manifest/src/test/features 和 fixture marker、APFS 保留 artifact。
8. missing-node baseline PASS；只应用 a79；实际 wrong npm:Matches 诊断令精确 same-target 断言失败、资源审计 VALID；恢复/touch；restored PASS，bin SHA 同 baseline；项目 compare KILLED。始终零派发。
9. 完整后验 source/runtime/tools/shortTMP 与 artifact copies；确认 source baseline、全部正常资源proof/signals0、shortTMP空、无active Rust/target-worker open-files。保存 true metadata 的最终副本后关闭 gate/scope，拒绝125，回传 root正式释放窗口。
10. 释放后仅归档小型原始材料、AST/差异/文档检查和普通本地 archive commit；没有再运行 Rust/fixture 或读取共享 target。后续提交结果放本树 ignored closeout，再向 root交回SHA/clean。

初次 schema/link 清单错误、此前静态 controller修正及 EOF whitespace错误仍在旧准备目录，未改写。所有首失败均不计 RED/K；本轮新增的两个 K 来自新bound5的实际六阶段和比较。
