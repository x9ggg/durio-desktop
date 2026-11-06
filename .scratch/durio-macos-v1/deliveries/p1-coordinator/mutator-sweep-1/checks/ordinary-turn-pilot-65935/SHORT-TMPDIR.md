# 短 TMPDIR 准备：未执行新 baseline

固定 HEAD `65935cf00aea828eb946e307f59759d091f88335`。首次 SUN_LEN startup INVALID、原 long-TMPDIR command／environment／plans／driver 和原始 baseline 全部保留；`long-material-preservation.json` 记录原 58 个文件哈希，准备后逐项相同。原产品、Rust fixture、Node／Pi runtime 和旧 worker command 原字节不变。本段只新增私有目录、wrapper／环境／计划与路径校验记录，未启动 Cargo、baseline 或 mutant。

## 唯一私有根

实际路径：`/private/tmp/d15-key84e7j`。由本次 `tempfile.mkdtemp(prefix="d15-", dir="/private/tmp")` 唯一创建，非 symlink；mode=0700，uid=501，gid=0，device=16777230，inode=221021922。完整身份见 `short-tmp-identity.json`，同字节复制到 worker 的 `.measurement-ordinary/short-tmp-identity.json`。没有给任意 /private/tmp 范围放行。

新 wrapper 把这个确切路径作为常量，只新增它及其子目录的 cwd 范围；原 worker／共享 target 范围保持。启动前、结束前和针对该短根内进程的每次清理资格检查时，都验证真实路径、无 symlink、owner／gid／device／inode 和0700权限。已有本次后代链、正 PID、匹配 start、匹配 fresh cwd 的要求不变；仅允许 TERM，没有 group 或 KILL。身份变化、未知 cwd 或不退出保留 INVALID。

路径谓词仅做 Python 元数据／路径校验：精确根及子目录允许，根名相似的 sibling、/private/tmp 本身和任意其他/private/tmp目录拒绝。没有调用 main、cargo、ps 或信号。

## 实际 socket 长度

已读取固定 worker 中 AppDataArea.run_dir() 的 root/run，以及 SupervisorHub.start 的 supervisor.sock、Gateway ControlSocket.bind 的 gateway.sock。Fx 数据目录使用锁定 tempfile 3.27.0 的默认 tempdir：.tmp 前缀4字节、6个随机char、空后缀。采用每char最多4个UTF-8字节的保守目录名上界28字节，而非只按实际alphanumeric ASCII估计。

| socket | 最坏 UTF-8 字节数 | 必须小于 | ASCII 示例字节数 |
| --- | --- | --- | --- |
| supervisor.sock | 74 | 104 | 56 |
| gateway.sock | 71 | 104 | 53 |

`socket-length-shorttmp.json` 保存实际拼接、边界计算和源码 SHA；没有试绑定 socket，也未改生产 socket 实现。

## 新命令与冻结材料

新文件仅为 `command-shorttmp.py`、`environment-shorttmp.json`、`baseline-shorttmp.plan.json`／`mutant-shorttmp.plan.json`、`baseline-command-shorttmp.json`、`comparisons-shorttmp/` 与身份／校验记录。新输出根为 `runs/shorttmp/`，与旧 `runs/baseline/` 分开。四个 mutant 只是静态未执行计划，仍无运行授权。

`baseline-command-shorttmp.json` 提供完整 argv、worker cwd、环境和身份文件。实际测试完整名称、--exact／默认捕获／--show-output、fixture及runtime均不变；仅替换wrapper路径、TMPDIR和对应输入身份记录。基线与未来mutant的新计划只有phase不同，不会把旧INVALID或不同argv当成比较基线。

新 wrapper SHA256：`fa9c67899432fd21ef512db363a25a2a4de8dee8a9e9c2accfce24df05354722`。
新 baseline plan SHA256：`342b1574a564a3be079224eab962783d1b86553dcdddcc695afabd551966a321`。
新 driver SHA256：`8db9677402d7fdd012a18e97cac5a2e0c86f155bb5578b069144f0b60e48d14d`。

`command-shorttmp.diff` 只展示新旧wrapper差异；原件未覆盖。`ready-shorttmp.json` 绑定新文件hash及目录身份，后续实际开始前需再核对所有原source／fixture／runtime和新文件hash、私有根身份、共享target无使用及空间≥5GiB。

当前仅准备就绪：等待72实际窗口明确释放，以及协调者另给一次baseline窗口。不会因磁盘变动或准备通过自动重跑；若再次无效仍保留诊断并停止，不启动mutants。
