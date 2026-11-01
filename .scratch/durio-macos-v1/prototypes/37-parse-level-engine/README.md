# 解析级 TS／JS 引擎资源原型（可丢弃）

**状态：全部实验已运行，结论与待裁定清单见报告 §10／§12；没有准入决议，不是产品，也不是产品验收。** 责任票：[票 37](../../issues/37-parse-level-engine-resource-prototype.md)；结论、证据边界与待裁定事项见 [报告](REPORT.md)，逐步操作见 [日志](LOG.md)。

引擎：`typescript@6.0.3` 的 `createLanguageService`（宿主提供磁盘版本），按样本自身 tsconfig／jsconfig／project references 建 Program，逐文件用 checker 把每个标识符解析到声明（refs）、把每个调用解析到被调函数（calls）、把每个模块说明符解析到文件（imports），写入 `node:sqlite` 索引库；对照组是 `web-tree-sitter@0.27.1` 的符号级 pass。不调用模型、不实现产品。

从本目录运行（每次在 `experiments/runs/` 新建独立目录，不覆盖旧证据；样本与 `node_modules` 不入仓库）：

```sh
node --test lib/                                                   # 夹具行为测试（mini／refs／js）
node run.mjs --label ant-design -- --sample samples/ant-design --mode cold,incremental,queries   # 主样本：冷构建＋单文件变更＋按需查询
node run.mjs --label tldraw -- --sample samples/tldraw --mode cold --dispose                      # monorepo＋project references，逐项目释放
node run.mjs --label documenso -- --sample samples/documenso --mode cold --dispose                # npm workspaces，无 references
node run.mjs --label tooljet-js -- --sample samples/tooljet/frontend --config jsconfig.json --mode cold   # 无类型 JS（jsconfig）
node run.mjs --label ts-ant-design --script treesitter.mjs -- --sample samples/ant-design         # tree-sitter 符号级对照
node report.mjs experiments/runs/<run-id>                                                          # 汇总某次运行为 Markdown
```

目录：`lib/`（config 项目发现、host、extract 抽取、store 索引库、index-build 冷构建、incremental 变更场景、ls-queries 按需查询、measure）、`engine.mjs`（子进程引擎）、`treesitter.mjs`（符号级对照）、`run.mjs`（采样 RSS 的 harness）、`report.mjs`、`fixtures/`（三个合成夹具）、`samples/`（冻结的样本克隆，gitignore）、`experiments/runs/`（逐次证据：result.json、events.jsonl、index.sqlite）。

文件与证据仅本地保留，未提交、未推送。

有效主实验（其余为冒烟、早期或口径修正前的运行，目录保留）：`ant-design-c17623`（cold＋incremental＋queries）、`ant-design-final-0b3bf5`（环境模块修正后的 cold）、`ant-design-heap1024-121ecf`／`…heap1280-edf8c6`／`…heap1536-747914`（OOM）／`…heap2048-c8a290`（通过）、`ant-design-types-empty-22c039`、`ant-design-shards4-bc4303`、`ant-design-sharddir2-328640`、`ts-ant-design-33f285`、`tooljet-jsconfig-0d82b8`／`…heap1024-d4968a`／`…heap2048-4edf4c`、`tooljet-tsconfig-ae6220`、`documenso-bd6099`／`documenso-heap2048-b84f65`、`tldraw-nodeps-d7844f`、`tsc6-ant-design`／`tsgo7-ant-design`（`/usr/bin/time -l` 输出）。

**样本已删除（2026-11-01，用户指示）**：`samples/` 下四个克隆与其 node_modules、`vendor/ts7/node_modules` 已删，`experiments/runs/` 的证据保留。复测时按下列 commit 重建（依赖只用 `--ignore-scripts` 安装；ant-design 无锁文件，依赖版本会随日期漂移）：

```sh
git clone --depth 1 https://github.com/ant-design/ant-design samples/ant-design && git -C samples/ant-design checkout 0d9dc4690e4ace97d9402fca684d40eb98357e68 && (cd samples/ant-design && npm install --ignore-scripts --no-audit --no-fund)
git clone --depth 1 https://github.com/documenso/documenso samples/documenso && git -C samples/documenso checkout 503cd1aa1c7507ef8cadf476a7998bec7673f6d2 && (cd samples/documenso && npm ci --ignore-scripts)
git clone --depth 1 --filter=blob:none --sparse https://github.com/ToolJet/ToolJet samples/tooljet && git -C samples/tooljet sparse-checkout set frontend && git -C samples/tooljet checkout 6bfec3f1fa4d68d583a2ed75f96e796fd6ebbbb5 && (cd samples/tooljet/frontend && npm install --ignore-scripts --legacy-peer-deps)
git clone --depth 1 https://github.com/tldraw/tldraw samples/tldraw && git -C samples/tldraw checkout 9e700c63f66c040f172dbd7fef936a888ac4b8cc && (cd samples/tldraw && pnpm install --ignore-scripts)   # 本会话未能安装依赖
(cd vendor/ts7 && pnpm install --ignore-scripts)   # TS 7 参照
```

`--depth 1` 克隆若已不含该 commit，去掉 `--depth 1` 后再 checkout。
