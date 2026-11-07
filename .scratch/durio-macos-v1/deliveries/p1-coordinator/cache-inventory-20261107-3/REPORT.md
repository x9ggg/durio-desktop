# P1 Rust 缓存只读盘点

本次没有建议执行的删除路径。只有一份缓存同时具备明确来源且无目录外硬链接，表观 allocated 约 0.23 MiB，对 73 → 74 的 native/full 空间预算没有实质帮助。73 仍独占 Rust、共享 target 和原生调试窗口。盘点结果只供协调者审阅。

## 可复核路径

| 绝对路径 | 文件 | Logical bytes | Allocated bytes |
| --- | ---: | ---: | ---: |
| /Users/nineofour/.codex/worktrees/durio-p1-mutator-sweep/Durio-desktop/target/mutator-target/debug/incremental/build_script_build-28gyq1inspfa6 | 9 | 219,079 | 241,664 |

该目录内是一代编译缓存，含 5 个对象、3 个增量数据库及 1 个空锁文件。目录 dev/inode 为 16777230/222332534，uid 为 501，模式为 0755。子项均同卷同 uid，无越界硬链接、软链接、特殊文件或扫描时识别到的变动。精确时间、元数据摘要与证据 SHA-256 见 [机器可读清单](/private/tmp/durio-p1-cache-inventory-UecU1gp3/cache-candidates.json)。

55 coverage 的独占构建实际使用共享 target，构建进程于 2026-11-07 02:26:55.467928Z 至 02:27:55.358128Z 运行并自然 exit 0。原始 Cargo JSONL 中 5 个重编单元与该窗口新建的 5 个目录按 crate 一一对应，包括来源为 55 工作树的 desktop `build.rs`。候选目录与全部生成项都落在这个窗口内，顶层身份与 04:55 的历史快照一致。构建生成的 `debug/build/durio-desktop-a57b012a2cdf628a/build-script-build` 是单独工件，继续保留。两项实际用例和 coverage/crapper 已归档，02:39:28.701124Z 的 release 记录无相关进程或句柄。后续编译可能重建这份小缓存。 [构建进程](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/coverage-1/build.process.json) · [Cargo 原始输出](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/coverage-1/build.stdout.jsonl) · [释放记录](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/55-authorized-seatbelt-command/probe-nonblocking-20261107/coverage-1/RUST-RELEASE.json)

## 保留范围

- 05:19:26Z 的共享 target 盘点中，82 个顶层目录的身份、mtime、后代普通文件计数及大小汇总，均与上次快照排除已删四路径后吻合。普通文件共 7,995 个条目。共享表观合计 logical 1,156,565,517 B、allocated 1,172,287,488 B。已归属 55 的另一个 `durio_supervisor-3d2v5td6rswd6` 有 55 个目录外硬链接。全共享有 17 个目录带目录外硬链接，含两份约 544 MiB 的旧 protocol 缓存，它们曾在 11-07 重新生成缓存代，全部保留。余下 64 个无目录外硬链接的旧目录也保留，检得的 11-04/05 回执未将具体目录唯一绑定到已结束的构建。 [前次快照](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/cache-reclamation-20261107-2/inventory-before.json) · [前次结果](/Users/nineofour/.codex/worktrees/durio-p1-remaining/Durio-desktop/.scratch/durio-macos-v1/deliveries/p1-coordinator/cache-reclamation-20261107-2/result.json) · [共享元数据](/private/tmp/durio-p1-cache-inventory-UecU1gp3/shared-incremental.json)
- 先回读 `git worktree list`，再限定 38 个本轮已知 P1 路径下的 `target/debug/incremental`。非空只有 INT（57 个目录，allocated 331,599,872 B）与已整合的 72 来源树（3 个目录，allocated 171,462,656 B）。INT 为活动整合树。72 的三个目录共有 286 个目录外硬链接，且同一来源保有原生工件和证据。56 的 `measurement56-control` 是控制档案，55、61 的 coverage/固定依赖及其他未归属路径保留。 [本地元数据](/private/tmp/durio-p1-cache-inventory-UecU1gp3/local-incremental.json)
- 大小以普通文件条目汇总。APFS clone、硬链接和同期卷活动会影响实际回收量。05:26:26Z 的 `df -k` 显示可用 5,627,940,864 B，约 5.24 GiB。只记录观察值，后续每次构建仍按协调约定 fresh ≥4 GiB。

## 复核边界

本次只读取协调记录、归档回执、Git 身份及上述缓存元数据，只在报告目录写入。盘点期间没有断言进程或句柄已空。协调者如评估该精确路径，须等 73 显式释放后独占窗口，查空进程和句柄，重验设备／inode／uid／类型／时间及子项元数据摘要，并留存当时受保护的二进制、coverage、fingerprint 和所有范围外路径证据。产品源码、工作树、native 包、原始输出、回执、首次失败和固定依赖均保持原位。
