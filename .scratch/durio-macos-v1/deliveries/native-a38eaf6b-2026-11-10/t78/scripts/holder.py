#!/usr/bin/env python3
"""Synthetic lock holder for the Tier A blocked-startup check (adapted from p1-native-final-2026-11-09/scripts/holder.py).
holder.py DATA_DIR LOG STOPFILE: flock DATA_DIR/durio.lock, listen on DATA_DIR/run/activate.sock, answer every
forwarded open request with byte 0 (refuse), log receipts; release and exit when STOPFILE exists.
Touches only DATA_DIR (an isolated HOME's data area, never the real one)."""
import base64, fcntl, json, os, select, socket, sys, time
data, log, stop = sys.argv[1:4]
os.makedirs(os.path.join(data, "run"), mode=0o700, exist_ok=True)
lock = open(os.path.join(data, "durio.lock"), "ab")
fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
ep = os.path.join(data, "run", "activate.sock")
srv = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM); srv.bind(ep); srv.listen(4)
def note(o):
    with open(log, "a") as f: f.write(json.dumps(o) + "\n")
note({"at": time.time_ns(), "event": "ready", "pid": os.getpid()})
while not os.path.exists(stop):
    r, _, _ = select.select([srv], [], [], 0.5)
    if r:
        c, _ = srv.accept(); c.settimeout(3); req = b""
        try:
            while len(req) <= 65536 and (ch := c.recv(4096)): req += ch
        except socket.timeout: pass
        c.sendall(b"\x00"); c.close()
        note({"at": time.time_ns(), "event": "request", "requestBase64": base64.b64encode(req).decode(), "reply": 0})
srv.close(); os.unlink(ep); fcntl.flock(lock, fcntl.LOCK_UN); lock.close()
note({"at": time.time_ns(), "event": "released"})
