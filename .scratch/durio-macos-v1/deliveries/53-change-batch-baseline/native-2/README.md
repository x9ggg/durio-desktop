# 票 53 补证：Change Batch 卡片的原生 WebView 观察（2026-11-03）

## 构建与环境

- 代码：分支 `codex/p1-native-53-55`，提交 `1a4293df3ad01c9edbb40fa760fadb910434877d`（集成分支 tip，含 50、53、54、55、69），本次未改产品代码。
- 构建：`deliveries/50-edit-and-save/scripts/desktop-check.sh build`（前端 build＋`durio-supervisor`＋`durio-desktop --features tauri/custom-protocol` debug，页面经 `tauri://` 加载）。
  - `target/debug/durio-desktop` SHA-256 `9044446d5c4666d1812f1572856563a33b7f35207d00e70e9184765a3c992ed0`
  - `target/debug/durio-supervisor` SHA-256 `8e95efef8ae837dab0ffd658a5255f262ce058736353e31ec02939c2875da89a`
- 隔离 HOME：会话 scratchpad 下 `n5355/iso/home`（启动时经 `/tmp/durio-check-<pid>` 短链接）；`desktop-check.sh seed` 经产品打开流程预置当前 Workspace `n5355/ws53`（Workspace `01a1a180-3f6d-728f-80f9-b6c81e76cdd5`），不经系统面板。
- 模型：`DURIO_MODEL_*` 开发接缝指向本机假上游 `scripts/fake-upstream/serve.mjs`（`http://127.0.0.1:52746/v1`，合成凭证，经环境变量 `DURIO_SYNTH_KEY` 传入）；未调用真实模型，未读写 Keychain。
- 发送前门槛：启动自检「隔离自检通过」；工具链在界面中经「发现工具链」只读发现本机 Homebrew node 26.8.2／npm 11.19.1／pnpm（corepack shim）并「确认登记所选」（登记只写隔离数据区）。过程截图见[票 55 native-2](../../55-authorized-seatbelt-command/native-2/README.md)。
- 驱动：cmux-cua 像素点击＋前台键入；GUI 锁按简报取得并释放。

## 观察

Workspace 初始内容：`notes.md`（44 字节）、`durio-marker.txt`（23 字节）、`.env`（一行 `UPSTREAM_KEY=<与模型凭证相同的合成值>`）。

| 步骤 | 观察 | 截图 |
| --- | --- | --- |
| 含 `.env` 时发送 `run durio-fake:shell-ok`（Run `01a1a184-f11d-7721-b58f-620ec7d6c8fd`） | Trace 详情：「Change Batch #1 · 基线不完整，已阻止写入」，批次 `01a1a184-f13b-70d7-9522-73aec30f18de`，基线版本 `01a1a184-f145-73b3-8eaa-cc925d3eb5bc · 捕获于 2026-11-03T13:06:46.725Z`，保护范围「ws53 下 2 个文件、0 个目录、0 个链接，共 67 字节；不按 ignore 规则排除」，保护状态「不完整：1 项未能保护，未开始写入」，未能保护「`.env` — 含宿主已知的秘密：原样保存会泄露，脱敏后又不是原版本，未保存」。ToolCall #1 · bash · **未执行**：「写入前基线不完整（1 项未能保护），未开始写入，命令未执行」，实际执行者「executionSupervisor（未启动）」，执行边界「未交给执行监督器」，完整输出「未保存」。Run 以「失败 · 模型调用」结束（假上游拒绝缺少工具结果的续请求，属预期）。 | `53-n01-env-blocked-batch.png`、`53-n02-env-blocked-run-list.png` |
| 宿主侧核对 | Workspace 未出现 `durio-ran.log`，三个文件 SHA-256 不变；数据区与执行侧缓存 `grep -rl` 合成凭证 0 命中 | `core-db-readback.txt` |
| 删去 `.env` 后再发送（Run `01a1a185-a17a-7137-ae1a-10e391fb1966`） | 「Change Batch #1 · 写入者已收束，写入归属已释放」，批次 `01a1a185-a193-766c-878a-d68f21c63e7f`，基线版本 `01a1a185-a194-7281-a8e4-f648c3ed2bff · 捕获于 2026-11-03T13:07:31.860Z`，保护范围同上（2 个文件、67 字节），保护状态「完整」；ToolCall #1 · bash · 退出码 0，实际执行者 executionSupervisor（pid 9957），执行边界为 Seatbelt（可写＝Workspace、执行侧 home、本 Run tmp、pnpm 锁目录；只读执行＝`/opt/homebrew`、CLT；禁区＝应用数据区、`~/Library/Keychains`）；Run「已完成 · SYNTHETIC_TOOL_REPLY」，Workspace 出现 `durio-ran.log`（`ran`） | `53-n03-complete-batch.png`、`53-n04-complete-run-list.png` |
| 核心库只读回读（⌘Q 后） | `change_batch` 两行：`blocked`／`released`，各有 `baseline_id`；两个 `code_checkpoint` 各含 `notes.md`、`durio-marker.txt` 两项，`content_blob` 等于源文件 SHA-256；`checkpoint_gap` 仅 `.env` / `secretContent`；`tool_call` 第一条 `notStarted`、无监督器 pid，第二条 `exited`、pid 9957 | `core-db-readback.txt` |

批次卡片在批次结束后显示「写入者已收束，写入归属已释放」，不是 `open` 的「基线完整，持有写入归属」；后者只在 Run 进行中可见，本次未截到进行中的画面。

**无效尝试（保留说明）：** 第一次键入的 `durio-fake:shell-ok` 进入输入框后首字母成了大写（`Durio-fake:shell-ok`；来自系统自动大写还是键入合成未查），假上游按大小写敏感匹配，落到默认 `ok` 场景、只回文本，没有 ToolCall，也就没有批次（列表中「已完成 · SYNTHETIC_MODEL_REPLY」那一条）。之后改为键入 `run durio-fake:shell-ok`。

## 文件与 SHA-256

| 文件 | SHA-256 |
| --- | --- |
| `53-n01-env-blocked-batch.png` | `bbff3bf151ea1b4893fafce36eb021716ba4b3451e7722ee2ce665bbcb96f80c` |
| `53-n02-env-blocked-run-list.png` | `ab6d5d166ab3e8c68a885a7df02c7d433671ebbb879de3c42db58d5205fdf2b3` |
| `53-n03-complete-batch.png` | `e5b6e81d5ea34e1c31123623d9312ad3b7b78fb231a50750b386b415ca08cfa2` |
| `53-n04-complete-run-list.png` | `9b8beb6e2e01900af6b31da4f990327a12457e4cb1a7fb47360fa607c9771162` |
| `core-db-readback.txt` | `73a29bde0ce98bdf183e6b3f5ddeb6686f5fdf53c28d5df023ac1841041669a6` |

应用日志（两次启动）存于票 55 native-2：`app-launch1.log`（本页的两次 Run）。
