#!/usr/bin/env python3
"""在系统临时目录验证真实文件系统是否能提供非 UTF-8 文件名。"""
import json
import os
import tempfile

observed = []
with tempfile.TemporaryDirectory(prefix="durio52-filename-") as folder:
    for name in [b"bad-\xff.txt", b"bad-\xc0\x80.txt", b"valid-\xef\xbf\xbd.txt"]:
        try:
            with open(os.fsencode(folder) + b"/" + name, "wb") as stream:
                stream.write(b"synthetic")
            observed.append({"nameHex": name.hex(), "created": True})
        except OSError as error:
            observed.append({"nameHex": name.hex(), "created": False,
                             "errno": error.errno, "message": error.strerror})
    listed = [name.hex() for name in os.listdir(os.fsencode(folder))]
print(json.dumps({"platform": os.uname().sysname, "observed": observed,
                  "listedNameHex": listed}, ensure_ascii=False, indent=2))
assert observed[0]["created"] is False
assert observed[1]["created"] is False
assert observed[2]["created"] is True
