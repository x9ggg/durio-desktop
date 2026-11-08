#!/usr/bin/env python3
"""blocked profile 的合成持锁者：holder.py PARAMS.json

在 blocked 数据区放哨兵、对 durio.lock 取 flock、在 run/activate.sock 收一条转交请求并回拒绝字节 0。
stdin 关闭即释放并退出 0。只触碰 blocked profile 自有数据区。
"""
import base64
import fcntl
import json
import os
import select
import socket
import sys
import time

import nf_common as c

SENTINELS = {
    "durio.lock": b"native-final holder lock sentinel\n",
    "exit.marker": b"holder-sentinel",
    "core.db": b"NOT-A-DATABASE native-final holder sentinel\n",
    "logs/host.log": b'{"event":"native-final-holder-sentinel"}\n',
}


def main(params_path):
    params = c.load_params(params_path)
    lay = c.layout(params)
    data = c.inside(lay["base"], lay["profiles"]["blocked"]["data"])
    c.owned_dir(data)
    if any(data.iterdir()):
        raise ValueError("blocked data area must start empty")
    for relative, content in SENTINELS.items():
        path = data / relative
        path.parent.mkdir(mode=0o700, exist_ok=True)
        with path.open("xb") as f:
            f.write(content)
    lock = (data / "durio.lock").open("ab")
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    run = data / "run"
    run.mkdir(mode=0o700)
    endpoint = run / "activate.sock"
    server = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    server.bind(os.fsencode(endpoint))
    server.listen(4)
    receipts = c.inside(lay["base"], lay["holder"] / "receipts.jsonl")
    c.bind(lay["holder"] / "ready.json", {"pid": os.getpid(), "at": time.time_ns(),
                                          "sentinels": {k: c.sha(data / k) for k in SENTINELS}})
    print(json.dumps({"holder": os.getpid()}), flush=True)
    while True:
        ready, _, _ = select.select([server, sys.stdin], [], [])
        if sys.stdin in ready and not sys.stdin.buffer.read1(1):
            break
        if server in ready:
            conn, _ = server.accept()
            conn.settimeout(3)
            request = b""
            while len(request) <= 64 * 1024 and (chunk := conn.recv(4096)):
                request += chunk
            conn.sendall(b"\x00")  # 原实例没有接收打开请求
            conn.close()
            with receipts.open("a") as f:
                f.write(json.dumps({"at": time.time_ns(), "requestBase64": base64.b64encode(request).decode(),
                                    "reply": 0}) + "\n")
    server.close()
    endpoint.unlink()
    fcntl.flock(lock, fcntl.LOCK_UN)
    lock.close()
    c.bind(lay["holder"] / "released.json", {"at": time.time_ns(),
                                             "sentinels": {k: c.sha(data / k) for k in SENTINELS}})


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    main(sys.argv[1])
