"""Operate the Q2 loopback-only fixture after the candidate's GUI window is approved."""
import hashlib
import http.client
import json
import os
from pathlib import Path
import select
import sqlite3
import ssl
import subprocess
import sys
import time

import controller
from prepare import BASE, DATA, HERE, SNAP, bind, sha

OUT = HERE / "synthetic-model-2"
CERTS = BASE / "synthetic-model-2"
CA = BASE / "synthetic-ca.pem"
NODE = SNAP / "apps/desktop/sidecars/node/bin/node"
SERVE = SNAP / "scripts/fake-upstream/serve.mjs"
TARGET = BASE / "workspace/durio-marker.txt"
SCENARIO = "held-gated-write"
SYNTHETIC = "durio-native51-only-synthetic"


def certificate():
    CERTS.mkdir(mode=0o700)
    os.umask(0o077)
    ca_key, leaf_key, request, leaf = (CERTS / name for name in ("ca.key", "localhost.key", "localhost.csr", "localhost.pem"))
    extensions = CERTS / "localhost.ext"
    extensions.write_text("basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\n"
                          "extendedKeyUsage=serverAuth\nsubjectAltName=DNS:localhost,IP:127.0.0.1\n"
                          "subjectKeyIdentifier=hash\nauthorityKeyIdentifier=keyid:always,issuer\n")
    env = {"PATH": "/usr/bin:/bin", "HOME": str(BASE / "home")}

    def openssl(*args):
        return subprocess.run(["/usr/bin/openssl", *args], env=env, cwd=CERTS,
                              capture_output=True, check=True).stdout

    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-sha256", "-days", "1",
            "-subj", "/CN=Durio Q2 fixture CA", "-addext", "basicConstraints=critical,CA:TRUE",
            "-addext", "keyUsage=critical,keyCertSign,cRLSign", "-addext", "subjectKeyIdentifier=hash",
            "-keyout", ca_key, "-out", CA)
    openssl("req", "-new", "-newkey", "rsa:2048", "-nodes", "-sha256", "-subj", "/CN=localhost",
            "-keyout", leaf_key, "-out", request)
    openssl("x509", "-req", "-in", request, "-CA", CA, "-CAkey", ca_key, "-set_serial", "1",
            "-days", "1", "-sha256", "-extfile", extensions, "-out", leaf)
    bind(OUT / "certificate.json", {"caSha256": sha(CA), "serverSha256": sha(leaf),
                                   "verification": openssl("verify", "-CAfile", CA, leaf).decode().strip()})
    return leaf, leaf_key


def fetch(ready, method, route, *, tls=False):
    assert route in {"/__fake/requests", "/__fake/release"}
    if tls:
        conn = http.client.HTTPSConnection("127.0.0.1", ready["tlsPort"], timeout=3,
                                          context=ssl.create_default_context(cafile=CA))
    else:
        conn = http.client.HTTPConnection("127.0.0.1", ready["port"], timeout=3)
    try:
        conn.request(method, route)
        reply = conn.getresponse()
        assert reply.status == 200, reply.status
        return json.loads(reply.read())
    finally:
        conn.close()


def live(ready):
    return controller.image(ready["pid"]) == str(NODE.resolve()) and controller.started(ready["pid"]) == ready["started"]


def fixture():
    controller.check_bundle()
    original = json.loads(controller.MARKER.read_text())
    assert original["enabled"] is False and "modelTlsPort" not in original
    OUT.mkdir()
    leaf, key = certificate()
    env = {"DURIO_FAKE_UPSTREAM_KEY": SYNTHETIC, "DURIO_FAKE_UPSTREAM_TLS_CERT": leaf.read_text(),
           "DURIO_FAKE_UPSTREAM_TLS_KEY": key.read_text()}
    with (OUT / "upstream.stderr.txt").open("xb") as stderr:
        child = subprocess.Popen([NODE, SERVE], cwd=BASE, env=env, stdin=subprocess.PIPE,
                                 stdout=subprocess.PIPE, stderr=stderr)
        ready = {"pid": child.pid, "started": controller.started(child.pid)}
        try:
            assert ready["started"] and live(ready)
            assert select.select([child.stdout], [], [], 6)[0], "loopback fixture did not report readiness"
            line = child.stdout.readline()
            (OUT / "upstream.ready.txt").write_bytes(line)
            ready.update(json.loads(line))
            assert all(type(ready[key]) is int and 1024 <= ready[key] <= 65535 for key in ("port", "tlsPort"))
            assert ready["port"] != ready["tlsPort"]
            listeners = subprocess.check_output(["/usr/sbin/lsof", "-nP", "-a", "-p", str(child.pid),
                                                  "-iTCP", "-sTCP:LISTEN"], text=True)
            (OUT / "listeners.txt").write_text(listeners)
            assert {line.split()[-2] for line in listeners.splitlines() if line.endswith("(LISTEN)")} == {
                f"127.0.0.1:{ready['port']}", f"127.0.0.1:{ready['tlsPort']}"}
            assert fetch(ready, "GET", "/__fake/requests", tls=True) == []
            ready.update({"nodeSha256": sha(NODE), "serverSourceSha256": sha(SERVE), "caSha256": sha(CA),
                          "tlsPositiveControl": True})
            bind(OUT / "ready.json", ready)
            controller.mark(original | {"modelTlsPort": ready["tlsPort"]})
            controller.run("model-write")
        finally:
            controller.mark(original)
            release_error = None
            if "port" in ready and live(ready):
                try:
                    fetch(ready, "POST", "/__fake/release")  # Drain a held fixture even if the App quit early.
                except (OSError, ValueError, AssertionError) as error:
                    release_error = str(error)
            child.stdin.close()
            try:
                status = child.wait(timeout=8)
            except subprocess.TimeoutExpired:
                assert live(ready), "will not signal a different process"
                child.terminate()
                try:
                    status = child.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    status = None
            bind(OUT / "exit.json", {"pid": child.pid, "started": ready["started"], "status": status,
                                     "imageAfter": controller.image(child.pid), "markerEnabled": False,
                                     "fixtureDrainError": release_error})
    assert status == 0


def captured(ready):
    requests = fetch(ready, "GET", "/__fake/requests")
    return [{"ts": item["ts"], "method": item["method"], "url": item["url"], "authOk": item["authOk"],
             "scenario": item["scenario"], "bodyBytes": item["bodyBytes"],
             "bodySha256": hashlib.sha256(item["body"].encode()).hexdigest(),
             "hasToolResult": "toolResult" in item} for item in requests]


def observe():
    database = controller.selected(DATA / "core.db")
    path = controller.selected(TARGET)
    deadline = time.monotonic() + 90
    previous = None
    with sqlite3.connect(database.as_uri() + "?mode=ro", uri=True, timeout=2) as conn, (OUT / "gate-timeline.jsonl").open("x") as stream:
        while time.monotonic() < deadline:
            started_at = time.time_ns()
            conn.execute("BEGIN")
            gates = conn.execute("SELECT id, workspace_id, run_id, files, choice, asked_at, decided_at "
                                 "FROM buffer_decision WHERE occasion='hostWrite' ORDER BY asked_at").fetchall()
            drafts = conn.execute("SELECT workspace_id, target, content, saved_at FROM buffer_draft "
                                  "WHERE target=? OR path=? ORDER BY workspace_id", (str(TARGET), str(TARGET))).fetchall()
            conn.rollback()
            disk = path.read_text()
            if (gates, drafts, disk) != previous:
                stream.write(json.dumps({"startedNs": started_at, "endedNs": time.time_ns(), "hostWrite": gates,
                                         "targetDrafts": drafts, "disk": disk}, ensure_ascii=False) + "\n")
                stream.flush()
                previous = gates, drafts, disk
            if any(gate[4] == "writeFirst" for gate in gates) and disk == "WRITTEN_BY_DURIO\n":
                return
            time.sleep(0.02)
    raise SystemExit("native51 gate timeline did not reach an actual write in the observed window")


def main(argv):
    if argv == ["run"]:
        fixture()
        return
    ready = json.loads((OUT / "ready.json").read_text())
    assert live(ready)
    if argv == ["observe"]:
        observe()
    elif argv == ["held"] or argv == ["final"]:
        requests = captured(ready)
        assert requests and all(row["authOk"] and row["scenario"] == SCENARIO for row in requests)
        bind(OUT / f"{argv[0]}.json", requests)
        print(json.dumps(requests))
    elif argv == ["release"] or len(argv) == 2 and argv[0] == "release-at":
        requests = captured(ready)
        assert len(requests) == 1 and requests[0]["scenario"] == SCENARIO and requests[0]["authOk"]
        if len(argv) == 2:
            delay = (int(argv[1]) - time.time_ns() // 10**6) / 1000
            assert 0 <= delay <= 20
            time.sleep(delay)
        before = time.time_ns()
        released = fetch(ready, "POST", "/__fake/release")
        bind(OUT / "release.json", {"startedNs": before, "endedNs": time.time_ns(), "response": released})
        assert released == {"released": 1}
    else:
        raise ValueError(argv)


if __name__ == "__main__":
    main(sys.argv[1:])
