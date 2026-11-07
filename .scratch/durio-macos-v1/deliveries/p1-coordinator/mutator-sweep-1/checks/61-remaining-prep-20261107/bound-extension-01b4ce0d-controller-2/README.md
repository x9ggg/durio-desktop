# 61 十九点：当前静态入口（controller 2）

**产品 `01b4ce0d593543a70d7c121e54b92dca05ebcc98` 的 19 active／11 FQN 组已静态绑定，runtime gate=false。没有运行 Rust、夹具、guard、mutator、native parser 或共享 target。** 当前元数据在 source-only worker 的 `.measurement-61-v2`；[binding](binding.pre-commit.json) 固定源、工具和运行时身份。[checkpoint](checkpoint.json) 给出续做条件。

复用 [初版339源／49计划包](../bound-extension-01b4ce0d-1/README.md) 的未改源及19个补丁，不复制源或 runtime。初版包、旧 metadata 和所有旧017b／751／真实 F2 RED／首 guard INVALID 按 SHA 保留，见 [preserved-version-1](preserved-version-1.json)。只新增独立控制器、49份新计划和11份固定 scope；[source-reference](source-reference.json) 指向原始字节与已通过的静态检查，未机械重复源／补丁结论。

最小第一组 `wire-first` 先仅运行 baseline，精确 FQN：

```text
run_manager::tests::measurement_file_remaining::the_first_real_pi_file_step_is_consumed_as_new_work_before_stopping
```

其 `rm52`／`rm54` 共用同组、同参数、适用条件一致的有效 PASS；完整组别和命令见 [group-plan](group-plan.json)、[commands](commands.json)。独占 Rust 窗口仍由 root 逐组调度，当前没有执行权。

每组固定语义 [scope](scopes/) 进入共同 evidence inputs；激活 binding、实际 environment、工具和源／runtime manifest 也进入 inputs。动态窗口授权不改变共同 inputs：执行前把完整原字节保存到该次独立输出的 `root-authorization.json`，其 SHA、规范化 semantic SHA、固定 scope SHA 写入原始 `source_bound`。正常完成前复核实际授权及快照原字节未变；漂移立即 INVALID。独立 audit 回读原始 stdout、快照 SHA、固定 scope 的 receipt input SHA 与正常完成事实，不凭声明认定租约有效。

仅 `window_id`、`issued_at_utc`、`expires_at_utc` 不参与语义相等判断。source／environment／runtime／tools／receipt HEAD／FQN／authorized variants／scope 有差异都拒绝沿用该语义身份，须按实质影响重新验证；不能回改旧 plan／receipt 或缩小 inputs 强行 compare。固定 scope 包含该精确 FQN 的 baseline 和单点列表，实际 root lease 必须与其完全匹配；scope 本身始终注明不是执行授权。

实际首次窗口先 fresh 核对 339 源、已冻结闭包、编译器与环境并记录无注入、无其他 Rust／target handles 和每次新 build ≥4 GiB 余量。当前 Cargo／rustc null，历史身份仅 pointer；第一次激活前填入实际工具、更新固定 tool/environment scope 哈希，并把 false／active binding、环境与工具原件另存。以后的 nonce／时间变化不机械废弃仍适用 baseline；语义变化、不同 Git HEAD、实际失败／漂移或未覆盖风险才触发所需重验。项目 compare 的原有参数、输入和同 Git HEAD 约束保持。

runner 都是普通文件，`realpath==argv`。继承55 v2 的内层 `Popen` 900s／外层最大值、逐正PID完整身份 TERM 边界：仅 timeout／interrupt 可 TERM；普通退出残留不清理。自然 FIFO／lane 释放、产品正常 stop／shutdown、完整资源审计与实际 artifact 绑定先于业务结论。未派发 ToolCall 可写时要求 NotStarted，原始 Running 保留为业务事实；超时／编译／资源失败不计 K。

`r29` 已退休，不排队；共享 `not_started_for_gap` 是同1site／3scopes，位点增量0。`rm56/rm57` 仍是等待实际编译的 Fx。永久 native gate 回归与 helper gate scope 证据保持其原 FQN／argv／源身份，不能替代本包 baseline。当前十九点均未测，无新 K／S／compile INVALID。
