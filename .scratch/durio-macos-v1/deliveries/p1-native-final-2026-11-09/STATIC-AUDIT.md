# 静态审计（2026-11-09）

对象：本目录 `scripts/` 的全部文件，核对时工作树 HEAD 为 `6a25861bd3f10db37188458bbc4d2708ba58c046`。审计没有构建、没有启动 App、没有 seed、没有运行 cargo，也没有占用重型锁。结论只说明脚本层面的禁令和路径隔离；脚本在最终候选上的实际行为，仍以 [RUNBOOK](RUNBOOK.md) 的执行证据为准。

## 判定：PASS（静态范围内）

最终回执（输入哈希覆盖整个 `scripts/` 目录）：

- [06：launcher／marker 失败关闭](../../../checks/native-final-prep-20261109/06-test-launcher-final/receipt.json)，3/3 OK；
- [07：静态审计](../../../checks/native-final-prep-20261109/07-static-audit-final/receipt.json)，输出为 [static-audit-06.json](static-audit-06.json)：`ok=true`，19 处命中，未许可 0。

01–05 是同一会话中的前序轮次，全部 PASS，但绑定的是之后又修改过的脚本，原样保留，不作为最终结论：

| 回执 | 输出 | 被取代的原因 |
| --- | --- | --- |
| 02 | `static-audit.json` | 当时尚无 rustfmt 解析 |
| 03 | `static-audit-2.json` | 临时目录缺少子模块，rustfmt 报 mod 无法解析；错误计数区分大小写，漏计 "Error" |
| 05 | `static-audit-final.json` | 同上问题未修 |

最后两处修正：rustfmt 改在完整源码副本中解析，并把 guard 模板格式化。

## 禁令逐条

| 禁令 | 落实位置 | 静态核对 |
| --- | --- | --- |
| 不执行 `codesign` | pipeline 只用 `tauri build --no-sign --no-binary-patching`；A 冻结时记 `noSign:true` | 规则 `no-codesign`：0 命中 |
| 不执行 `security` | 无调用 | `no-security-cli`：0 命中 |
| 不执行 `tccutil`、不改 TCC | 无调用；Workspace、导出和数据都在 `/private/tmp/<base>` | `no-tccutil`：0 命中 |
| 不读取真实凭证、不访问钥匙串 | 壳内 `NoCredentials` 替换 `login_keychain()`；模型来源改为空、不读环境；平台账户主目录改为私有 `acct`，其下 `Library/Keychains` 是空的自建目录 | `no-keychain-api`：仅 prepare.py 的替换锚点文本。`keychain-paths`：仅禁区常量和私有空目录。`no-credential-env`：pipeline 只继承 `USER`／`LOGNAME`／`LANG`／`HOME`；壳内只读 `HOME`、`DURIO_NF_ACCOUNT_HOME`、`DURIO_NF_NONCE` |
| 不访问默认 App 数据区 | `nf_common.forbidden_roots()` 包含真实账户 `~/Library`、默认 `app.durio.desktop.dev` 的 Application Support／Caches／WebKit 和 `Keychains`。参数绑定、preflight、壳内 guard、launcher 都只做词法比较，从不 stat 或打开这些路径 | `default-app-area`：仅常量和负例夹具 |
| 不经 LaunchServices 启动或查询 | controller 直接 `execve` 壳二进制；A 去掉 `.app` 后缀冻结；RUNBOOK 规定 CUA 只按已核对的 PID 查询 | `no-launchservices`：0 命中 |
| 不联网 | 构建设置 `CARGO_NET_OFFLINE=true`；N 没有模型来源 | `no-network`：0 命中 |
| 不向非自有进程发信号 | 只有 controller 的二次实例超时分支，对象是自己刚 `Popen`、且 image 已核对的子进程 | `signals`：1 处，已许可 |
| 候选与 hook 产物不写死 | 全部来自参数文件；`guard.py bind` 核对 commit→tree、两组产品 `ls-tree` 相等、hook 绑定文件 SHA 及其记录、产物实际 SHA；之后每个脚本都核对参数与锁定副本逐字节一致 | `test_launcher` 用例「params changed after bind」被拒 |
| 重型动作经锁 | `pipeline.py` 和 `seed.py` 能独占锁文件即视为未在 `lockf` 内，直接拒绝 | 代码审阅（本次未运行） |

## 路径隔离

- **私有根**：参数 `base` 必须匹配 `/private/tmp/[a-z0-9]{3,12}`，绑定时新建为 0700。`targetDir` 不得位于 `base` 内。`base`、`targetDir`、`evidenceRoot` 在词法上都不得落入禁区。
- **profile 布局**：`base/n/{normal,blocked}/{home,acct,data,cfg,ldata,cache,log,tmp}`，两个 profile 互不共享。壳内 guard 把 Tauri 的 config、data、localData、cache、log 五个目录全部覆盖到 profile，并在认领前逐项回读实际解析值。
- **socket 预算**：按最长允许的 base（12 字符）计算，`activate.sock`／`supervisor.sock`／`gateway.sock` 最长分别为 58／60／57 字节，均 <104。
- **symlink 与所有权**：launcher、壳内 guard、holder、readback 用 `inside()` 与 `owned_dir()`／`owned_file()` 拒绝 symlink 祖先、非本人所有或组／他人可写的路径。06 用例实测符号链接的 data 目录被拒。
- **启动环境**：launcher 只接受参数文件一个参数，环境固定为 6 个变量。06 用例实测，`/bin/sh` 假二进制收到的环境去掉 sh 自身变量后恰为这 6 项；未启用、过期、默认 identifier、重定向到默认区、哈希不符、多余参数、参数被改都以 64 拒绝，且没有 exec。
- **覆盖锚点**：在当前树的产品源码上内存应用 7 个覆盖，均恰好命中一次。在完整源码副本中用 rustfmt 解析覆盖后的 `main.rs`（含全部子模块和 guard）与 `crates/platform`：0 个错误；格式差异只出现在壳插入的行（`main.rs:1`、`:14`，`macos.rs:201`），属于测试壳文本，不影响产品。

## 未覆盖与限制

- `shellcheck` 未安装，`rustc-llvm-wrapper.sh` 只做了 `bash -n`。
- Rust 部分只做了解析，没有类型检查或编译。guard 单测要到 RUNBOOK 第 5 步在锁内运行；之后才能确认 Tauri 接口（`config_mut`、`AppDirectoryOverrides`、`with_webview`）和 `objc_msgSend` 的编译与行为。
- `pipeline.py`、`seed.py`、`controller.py`、`holder.py`、`readback.py`、`coverage.py` 只做了语法和禁令词检查。它们的执行路径（`TAURI_CONFIG` 覆盖、插桩日志、seed 输出、holder 拒绝协议、SQLite 表名、llvm-tools 可用性）要在最终候选上首次运行时核对，失败按原样保留。
- 禁令扫描是正则级别的，不能证明子进程（tauri CLI、cargo、普通监督器、Gateway）内部不访问禁区。N 的普通监督器未改动：它按账户记录计算 Seatbelt 禁区，只涉及路径元数据。这一点在 RUNBOOK 中作为边界写明。
- 以上检查绑定 `6a25861b`。53／62、70 修复整合后必须在最终树上重跑 `static_audit.py` 与 `test_launcher.py`。
