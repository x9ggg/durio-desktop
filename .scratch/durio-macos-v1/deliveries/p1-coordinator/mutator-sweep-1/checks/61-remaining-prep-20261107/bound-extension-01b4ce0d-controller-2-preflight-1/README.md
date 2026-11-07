# 61 controller-2：独立 preflight，运行 gate 仍为 false

本包复用产品 `01b4ce0d593543a70d7c121e54b92dca05ebcc98` 的同一份 339 源文件和既有私有 Node26.13/Pi1.4 闭包，只新增元数据与计划。19 active、11 精确 FQN、49 计划保持；没有 Cargo build/test、rustc 编译、fixture 运行、共享 mutator-target 读写、guard、ps、信号或 activation。没有新 K/S/compile INVALID。

专属工作树为 `/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop`；source-only worker 没有独立 `.git`，其 receipt Git 归属是该工作树。预备、归档提交会推进 receipt HEAD，但产品来源和 worker 的 339 源仍由固定 source pin、[source manifest](source-manifest.json) 与 [source reference](source-reference.json) 绑定，不能把归档提交称为新产品实现。

[preflight-report](preflight-report.json) 记录全部 339 源的 SHA/大小/mode，确认当前是 baseline；复核私有闭包 22,001 个文件和 600 个链接，包括其已绑定的 Python 与旧 protocol source 两份外部依赖。闭包和源没有重复制或改写；历史安装 lock 与当前源码 lock 不同的原有限制继续保留，不声称当前源码的全新安装。没有输入漂移时不因租约 nonce/时间改变重复本次 preflight；实际 runner 仍执行自身要求的完整性核对。

本次通过 direct toolchain 路径只查询版本和解析身份：Cargo `1.99.1 (5f94df478)`、rustc `1.99.1 (58cf8f9c3)`、Node `v26.13.0`。原始 stdout/stderr 和准备脚本位于 [preflight-61-controller2-20261107-1](../preflight-61-controller2-20261107-1/)。检查范围内无 compiler/provider/runtime 注入变量；[environment](environment.json) 将实际 toolchain bin 前置到 PATH，让 Cargo 后续解析 rustc 时使用已核对的工具。环境中的共享 target 仅保存为路径字符串，本次没有访问。

| 身份 | SHA-256 |
| --- | --- |
| source manifest | `0d5f96fc9a35f0c877bba873252e8c0c1423afe3fc1fc1343e3fb90ff3b85efd` |
| runtime manifest | `20a5d3a9d318c09d31b5f816e14cc218a37dfd1479ae8c81253aa8c1092f15b3` |
| tool manifest | `462236d20cc4179d07cb272a09f55660d1c19ef34630689b6832e669f175c2e4` |
| environment | `ede6c2619fcb11ef4f94343c4333357f32b016a6452649c4f1a004bad2080d57` |
| wire-first scope | `21f649f33b1e5ecae86e3dc62ff544daaad566e95e5fae19d4bf98dbb3f77f30` |

本次 metadata 路径为 `/Users/nineofour/.codex/worktrees/durio-p1-61-remaining-prep/Durio-desktop/target/mutation-workers/61-extension-01b4ce0d-1/.measurement-61-v2-preflight-1`。旧 controller-2 归档和 `.measurement-61-v2` 全部原字节 SHA 保存在 [preserved-controller2](preserved-controller2.json)，准备结束时已逐项确认相同。新的 [binding.pre-commit](binding.pre-commit.json) 是归档提交前状态，`worker_head=null`、`runtime_authorized=false`；source-only seal 只会写入新 metadata 的实际 receipt HEAD，不激活。普通 hook 的实际结果保存在新 metadata 的 `normal-commit.stdout.txt`、`normal-commit.stderr.txt`、`normal-commit.receipt.json`，没有设置跳过 hook 的变量。

第一组仍为 [wire-first baseline](plans/wire-first/baseline.json)。[固定 scope](scopes/wire-first.json) 完整包含 `baseline/rm52/rm54`；[未授权模板](root-authorization.wire-first.unauthorized.template.json) 的两项授权标志为 false，实际 source-only seal 后的 worker HEAD 由新 metadata 的 `sealed.json` 给出。该模板的 15 字段与 controller-2 保持一致，所有组的 fixed scope 见 [scopes](scopes/)，执行与比较路径见 [commands](commands.json) 和 [group-plan](group-plan.json)。旧十九行及 FAIL/INVALID/retired 原件保持。

73 仍持有唯一编译窗口，随后 55 coverage 优先。61 真正开跑前仍需 root 的原字节 exact-group lease，以及当时 fresh 的无其他 Rust/target handles、每次新 build 至少 4 GiB 余量；随后才可 activation。先运行并接受 baseline 的业务、artifact 与资源审计 PASS，root 再放行本组两点；同组复用一份适用的有效 PASS，不逐点重跑 baseline。按 group-plan 逐组闭合；遇到真实失败或实质身份变化按影响重验。

动作记录：回读旧 false binding/seal 与普通 hook；新脚本仅哈希私有源/闭包、查询工具版本、核对无注入并生成 false metadata/11 scopes/49 plans；静态核对后普通提交，再执行既有 source-only seal。运行期资源检查和所有有限测量均留待 root 窗口。
