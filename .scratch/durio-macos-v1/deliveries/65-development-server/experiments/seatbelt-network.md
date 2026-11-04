# Seatbelt 本机监听过滤实验（2026-11-04，macOS 27.2 arm64，sandbox-exec）

脚本与 profile 在会话 scratchpad `t65exp/`（base.sb 为 deny default＋文件读放行＋loopback 出站拒绝）。

| profile 增项 | 服务 | 结果 |
| --- | --- | --- |
| 无 | `nc -l 127.0.0.1 P` | `nc: Operation not permitted`，curl 连不上 |
| `(allow network-bind (local ip "localhost:P"))`＋`network-inbound` 同 | `nc -l 127.0.0.1 P` | 宿主 curl 拿到应答 |
| 同上 | `nc -l 127.0.0.1 Q`（另一端口） | `Operation not permitted` |
| 同上 | `nc -l P`（通配 `*:P`） | **放行**；经本机 LAN 地址 192.168.100.135:P 也能连上 |
| 同上 | node `listen(P,'::1')`／`'localhost'`（→ `::1`）／默认（`::`） | 都放行 |
| `(local ip4 "127.0.0.1:P")`、`(local ip "127.0.0.1:P")` | — | profile 编译失败：`host must be * or localhost in network address` |
| 先 `(deny network-bind (local ip "*:P"))` 再 allow localhost | 通配与 127.0.0.1 | 都放行（无法区分） |
| `(local tcp "localhost:P")` | — | 可编译；产品采用（只 TCP） |

结论：Seatbelt 只能按端口强制；监听地址是否为 loopback 由宿主核对实际 socket（`listening_sockets`）。通配监听不算就绪、不打开浏览器，但进程本身不被边界阻止——已披露残余。
