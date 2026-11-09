#!/usr/bin/env python3
"""对比一个 bundle 与绑定文件的逐文件 SHA-256 和符号链接。用法：verify_copy.py APP BINDING OUT"""
import hashlib, json, os, sys
from pathlib import Path
app, binding, out = Path(sys.argv[1]), json.loads(Path(sys.argv[2]).read_text())["files"], Path(sys.argv[3])
files = {str(p.relative_to(app)): hashlib.sha256(p.read_bytes()).hexdigest() for p in sorted(app.rglob("*")) if p.is_file() and not p.is_symlink()}
links = {str(p.relative_to(app)): os.readlink(p) for p in sorted(app.rglob("*")) if p.is_symlink()}
r = {"app": str(app), "files": len(files), "match": files == binding,
     "diff": sorted(k for k in set(files) | set(binding) if files.get(k) != binding.get(k)), "symlinks": links}
out.write_text(json.dumps(r, ensure_ascii=False, indent=1) + "\n"); print(json.dumps({k: r[k] for k in ("files", "match", "diff", "symlinks")}))
