# 原生执行边界可行性原型（可丢弃）

**当前结果：文件门控 FAIL；不是产品，也未准入任何 Provider。**

问题：按 Workspace 路径生成的 Seatbelt 规则，能否阻止对禁区同一 inode 的 hardlink 访问？实测不能；[报告](REPORT.md)区分事实、推论、未运行项，并链接用户已确认的失败决议。

从仓库根目录运行：

```sh
node .scratch/durio-macos-v1/prototypes/29-isolation-boundary/file-gate.mjs
node .scratch/durio-macos-v1/prototypes/29-isolation-boundary/live-alias.mjs
```

每次在 `experiments/runs/` 新建独立合成目录，保留 profile、canary、结果 JSON；不覆盖旧证据。退出码 `2` 表示实际安全门控失败，`3` 表示对照不足／无法裁定。`file-gate.mjs` 的 `0` 也只表示该脚本所测子集通过，不表示六组验收通过。`live-alias.mjs` 只用于证实运行中失败，未复现时返回 `3`。

实验只使用合成文件和本机系统程序，不联网、不调用真实模型、不加载用户 Git 或 Provider 配置。`file-gate.mjs` 还使用已有 ad-hoc `bin/helper`，其源码为 `lib/helper.c`；本次未重编译或重签名。运行要求 macOS、Node、与本机架构一致的 helper；本轮版本见报告。

原有 `lib/profile.mjs`、`lib/net.mjs`、`lib/egress.mjs`、helper 与依赖保持原样。它们是未完成原型，不是通过安全审查的组件；`npm test` 的字符串／策略测试不证明 OS 隔离生效。不要把原有网络策略中的 benchmark 地址放行或 Mach 服务名单直接用于产品。

- [实验报告与证据](REPORT.md)
- [操作及验证日志](LOG.md)
- [责任决策票](../../issues/29-isolation-boundary-prototype.md)

文件与证据仅本地保留，未提交、未推送。
