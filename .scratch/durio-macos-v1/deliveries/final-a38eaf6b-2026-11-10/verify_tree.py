#!/usr/bin/env python3
"""只读：核对一个 bundle 目录与绑定 JSON 的 files 逐文件一致，并列出符号链接。用法：verify_tree.py DIR BINDING"""
import hashlib, json, os, sys
from pathlib import Path
d, b = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text())["files"]
got = {str(p.relative_to(d)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(d.rglob("*")) if p.is_file() and not p.is_symlink()}
links = {str(p.relative_to(d)): os.readlink(p) for p in sorted(d.rglob("*")) if p.is_symlink()}
print(json.dumps({"dir": str(d), "files": len(got), "match": got == b, "symlinks": links}))
sys.exit(0 if got == b else 1)
