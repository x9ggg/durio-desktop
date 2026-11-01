# 执行卷（V2 镜像）上的原生边界可行性原型（可丢弃）

**当前结果：V2 轮六组实验脚本均已运行；组 2／3／4／5／6 子集的全部断言符合预期，组 1 闭环以 npm 通过（pnpm 12 因硬编码 `/tmp` 锁目录不能在边界内运行，交用户裁定）。没有准入决议，不是产品，也不是产品验收。** 责任票：[票 33](../../issues/33-execution-volume-boundary-prototype.md)；结论、证据边界与待裁定事项见 [报告](REPORT.md)。

从仓库根目录运行（每次在 `experiments/runs/` 新建独立目录，不覆盖旧证据；镜像 `experiments/volumes/v2.sparsebundle` 由脚本自动创建并挂载到 `experiments/mnt/v2`，脚本结束后保持挂载，复核完用 `hdiutil detach <挂载点>` 卸载；脚本重新运行时会自动再挂载）：

```sh
node .scratch/durio-macos-v1/prototypes/33-execution-volume-boundary/file-gate.mjs       # 组 2 文件资源（修订判据）
node .scratch/durio-macos-v1/prototypes/33-execution-volume-boundary/net-gate.mjs        # 组 3 网络正反对照（需公网；DoH 判定）
node .scratch/durio-macos-v1/prototypes/33-execution-volume-boundary/dev-loop.mjs        # 组 1 闭环／耗时／强制 detach／Time Machine／Spotlight（约 5 分钟，需公网）
node .scratch/durio-macos-v1/prototypes/33-execution-volume-boundary/provider-gate.mjs   # 组 4／5 Git hooks、Pi 接缝、边界内 Codex、模型中继
node .scratch/durio-macos-v1/prototypes/33-execution-volume-boundary/revoke.mjs          # 组 6 撤销、后代、故障、外部卸载
```

退出码：`0` 仅表示该脚本所测子集符合预期，`2` 表示实际安全门控失败，`3` 表示对照不足或未决。只使用合成文件、假 canary、假 token／密钥与假上游模型服务；不读取真实凭证、不调用真实模型、不以 `sudo` 操作卷、不改系统安全配置。组 1 与组 6 各含一次对镜像的强制 detach，运行期间不要在挂载点内放置自己的工作。

目录：`lib/`（profile 生成、受控出口＋DoH、模型中继、假上游、执行卷管理、别名检测、harness；`profile.mjs`／`net.mjs`／`egress.mjs`／`helper.c` 源自票 29 原型，helper 新增 `statfs`／`link` 子命令并 ad-hoc 重编译）、`fixtures/`（合成 React／TypeScript 待办应用、flock 探针）、`diag/`（pnpm 12 定位脚本）、`experiments/runs/`（逐次证据：result.json、profile、脚本快照、源文件 SHA-256）。沿用票 29 README 的告诫：既有网络策略与 Mach 名单不是准入依据。

有效主实验：`file-gate-W2cSEP`、`net-gate-bJdVHj`、`dev-loop-8YoC9K`（前一轮 `dev-loop-bD7T6G` 仅 flock 对照为脚本问题）、`provider-gate-Dr1jyZ`、`revoke-nsKmWQ`；无效或中断的早期目录保留，见 [操作与验证日志](LOG.md)。

文件与证据仅本地保留，未提交、未推送。
