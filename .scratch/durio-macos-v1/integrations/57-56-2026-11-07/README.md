# 57 修复与 56 测量档案串行整合

本次只完成本地整合与证据保全；57 保持 open，最终技术关闭交 root。47／76 原正文及 open 不变，73／74 部分交付状态不变，61 保持 closed。

1. INT 从 `017b0a5b1eb6da79bf5c81d1f42c77198632d477` 正常快进至 57 最终源 `c96c8733944c8a8dc941116ad77ca27b99897775`（代码 `7511556b0ad9dca8beea66c043e0fa7a6c8e6989`）；tree 为 `11f447bf8cf717a334f010d68cf0ec60b4f5528a`。
2. 再以普通 merge commit `e0ee7fa92c7dae8487917e82bae3720c0a1ae1a2` 合入 56 源 `cba5e8c7a55145459bb50e42c85976490624d032`，tree 为 `673de4303380e3bd61ba009a33503abb62f7654e`。本次 incoming 838 个文件全为 56 指定目录内新增归档，产品零变化。
3. 最后只更新主题 README／SYNC 与本独立整合记录。没有推送、主线／GitHub 写入或任务关闭。

## 独立核对

57 相对初始 INT 共 1536 个文件变化，其中 1529 个为 fix 归档，另有责任票与 6 份产品／测试文件。最终纯归档提交相对正常代码提交为 138 个档案／票据变化，6 份产品／测试文件逐字保持。审批错误出口统一先阻止后续派发，再尽量记录当前 ToolCall 未执行；多重写入失败保留原错误，不虚构已保存结果。

独立核对了正常 hook2 的 staged tree 与 `7511556b` commit tree、290 份输入的提交字节、stdout／stderr 原始 SHA 与冻结 binary；正常完整检查审计 SHA 为 `e7c6a9a0bf271f01f2c81c8185c665052c46ee26cafb710a16db02e401e3e069`。既有结果为 Node 367／48／125；Rust 930 passed／0 failed／25 ignored。首轮 Clippy 位置失败、setter body 原样移动与实际成功提交均原样保留。

7 份 GREEN receipt 与原始产物、实际 mutator 的 6 份 receipt／两份 compare 绑定已独立回读 SHA。5 个生产函数与 2 个测试接缝 CRAP 均小于 10（最高 8.0691），dryer 0.8 无候选。57 实际 CLI 仅测 1 个新共享 helper site，在 stale／expiry 两场景各有 baseline→业务失败→restored；原 a08／a09 错误出口已删除归并，不计作旧两 site 的新 K。恢复 binary 与 baseline 不同的限制及库 lineage 仍保留，不改写历史结果或 receipt HEAD。

56 复用本 merger 已完成且仍适用的只读核对：6 receipt、18 raw、339 稳定 inputs、2 个有效 K、3 份 gzip 的压缩 SHA 与流式解压 binary SHA；baseline／两次 restored 的 binary 同为 `d6e8bb05c36d426987b5455d31101f4d3c94974b2b5c5f48a4590046d4268703`。产品 pin 是 `017b0a5b`，实际检查 HEAD 是 `f6672e8f`，最终档案提交身份为 `cba5e8c7`，三者分别保留。

56 没有在整合后产品 `7511556b` 上重跑。静态核对实际入口 `on_frame → ingest → event_fault`（本源码无名为 `on_run_event` 的函数）以及 sequence／apply／record_gap／ACK 的函数块，均与实测产品 `017b0a5b` 字节相同。六次实际业务快照只含 started／output／finished 帧，ToolCall／ModelRequest／上游请求均为零；脚本和 exact 断言也确认没有工具请求。因此 57 的审批错误出口／record_tool_end 改动不进入这两个场景，按此限定复用旧实测；不是 `7511556b` 上的新执行结论。见 [56 静态适用性](audit/56-static-applicability.json)。

两份来源归档子树及 47／76／73／74 票据 blob 在合并前后逐字核对；完整结果见 [preflight-audit.json](audit/preflight-audit.json) 与 [56 merge scope](audit/02-stage56/scope.json)。首次预检辅助脚本的三次 JSON 选择／形状／缺失快照路径组装错误，以及后续静态适用性读取器首次查找不存在的 on_run_event 名称中止，均照实记录，均是只读核对中止，不是测试 FAIL，也未启动 fixture 或修改源码。

## 检查与原始操作记录

既有确定性 Rust／full／coverage／mutator 结果继续适用，本 merger 未重跑，也未读写共享 target、安装依赖、运行 native／真实模型／真实 Keychain，未操作默认开发数据、证书签名、系统信任或 TCC。

57 是快进，没有新 commit／pre-commit 结果。56 普通 merge commit 的正常 pre-commit 原始结果为 SKIP，归档 Markdown 明确 excluded，不声称受维护文档已检查；[原始结果](audit/03-commit56/result.json)、[stdout](audit/03-commit56/stdout.txt)、[stderr](audit/03-commit56/stderr.txt)完整保留。受维护 README／SYNC 使用仓库正常文档入口与正常 pre-commit；本整合记录属于归档，最终普通文档提交的原始结果外置保存，避免把自身最终 HEAD 写入待提交内容。

外部完整操作目录：`/private/tmp/durio-p1-merge57-56-20261107-1/`。`01-ff57/`、`02-stage56/`、`03-commit56/` 同时保存在本目录 `audit/`；`04-doc-format/`、`05-doc-commit/` 与最终 `final-audit.json` 在外部保留实际 argv、exit、原始 stdout／stderr SHA、最终 HEAD／tree／clean 回读。Git mutation 均使用普通 subprocess 捕获，没有用 check:evidence 包装 commit，也没有绕过 hook；PNPM_VERIFY 保持 error。

## 剩余测量口径

原 62 点台账已有 32 个原位点有效 K（此前 30＋本次 56 两点）。57 新共享 helper 的 1 site／2 scopes K 单列。22 Fx（61 二十＋55 两）及 home/probe 1 未实测；原 4 compile INVALID、m11 历史 timeout 与其余历史结果不变。61／55 基于 `7511556b` 的静态准备不算测量，61 保持 closed；后续实际结果由 root 单独协调。
