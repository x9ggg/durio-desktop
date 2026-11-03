# 卷与目录身份事实（票 49 review-2，实现前）

2026-11-03，macOS 27.2 arm64。只用本轮自己的镜像与挂载点（会话 scratchpad 下 `r2-volumes/`、`r2-volumes/mnt`），全部已卸载；未操作现有卷。

- `volprobe.c`：只读探针。对目录给出 inode、设备号、创建时间、`statfs` 的卷格式与挂载点，并经卷根 fd 的 `fgetattrlist` 读 `ATTR_VOL_UUID` 与 `VOL_CAP_FMT_PERSISTENTOBJECTIDS`。
- `volume-matrix.sh`：对每个镜像依次挂载、探测卷根与 `proj`、`touch -t 202001010000 proj`、删除后同路径新建、卸载重挂。命令、退出码与输出都在 `matrix.log`；复制与建镜像的命令在 `commands.log`；镜像哈希在 `images.sha256.txt`（镜像未入库）。
  - `exfat-A.dmg`／`exfat-B.dmg` 是评审原镜像的副本（复制前后哈希一致，原件未挂载、未改动）。`fat.dmg`、`hfs.dmg`、`apfs.dmg` 为本轮新建。
- `devcheck.c` 与 `devcheck.stdout`：同一个 `getattrlist` 调用可同时请求 `ATTR_CMN_DEVID` 与卷 UUID；`statfs` 的 `f_fsid.val[0]` 等于普通路径的 `st_dev`；密封系统卷根 `/` 不相等（它在读取前已按根卷拒绝）。
- `apfs-reference-excerpt.txt`：APFS 第一方文档的相关原文。

结论：

| 卷格式 | 卷 UUID（getattrlist） | 持久对象编号能力 | `touch -t` 后 | 删除后同路径新建 |
| --- | --- | --- | --- | --- |
| APFS | 有，与 diskutil 一致 | 有 | 编号不变，创建时间回拨到 2020-01-01 | 新编号（16→17） |
| HFS+ | 有 | 有 | 编号不变，创建时间回拨 | 新编号（20→21） |
| exFAT | 有，与评审记录的 VolumeUUID 一致 | 无 | 编号、创建时间都不变 | 新编号（6→10）；review-1 曾观察到复用 |
| FAT32 | 有 | 无 | 不变 | **编号（2）与创建时间（1 秒精度）都与原目录相同** |

两个 exFAT 卷根的编号都是 5、创建时间为 0，只有卷 UUID 不同。APFS 文档写明 `apfs_next_obj_id` 是「下一个将分配给文件系统对象的标识」，但没有像事务号、文档号那样逐字写明「不得复用」；HFS+ 的目录编号只有 32 位用尽回绕后才复用（TN1150）。据此只在 APFS／HFS+ 上以「卷 UUID＋对象编号」确认目录身份；其他卷由用户裁定为打开时拒绝。
