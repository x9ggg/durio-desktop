#!/usr/bin/env python3
import difflib, hashlib, json, shutil
from pathlib import Path
REPO = Path(__file__).resolve().parents[5]
OUT = Path(__file__).resolve().parent
DEST = REPO / "target/native72-source"
CHANGED = {"Cargo.toml","Cargo.lock","apps/desktop/src-tauri/Cargo.toml","apps/desktop/src-tauri/tauri.conf.json","apps/desktop/src-tauri/src/main.rs","crates/platform/Cargo.toml","crates/protocol/Cargo.toml","crates/supervisor/Cargo.toml"}
assert not DEST.exists(), "use a fresh overlay"
def mirror(source,dest,rel=""):
    dest.mkdir()
    for path in source.iterdir():
        name = f"{rel}/{path.name}".lstrip("/")
        if not rel and path.name in {"target",".git",".metrics","node_modules"}: continue
        target = dest/path.name
        if name in CHANGED: shutil.copy2(path,target)
        elif any(x.startswith(name+"/") for x in CHANGED): mirror(path,target,name)
        else: target.symlink_to(path,target_is_directory=path.is_dir())
mirror(REPO,DEST)
patches=[]
def change(relative,transform):
    path=DEST/relative; original=path.read_text(); modified=transform(original)
    assert original != modified
    path.write_text(modified)
    patches.extend(difflib.unified_diff(original.splitlines(True),modified.splitlines(True),fromfile="a/"+relative,tofile="b/"+relative))
change("apps/desktop/src-tauri/Cargo.toml",lambda s:s.replace('name = "durio-desktop"','name = "durio-desktop-native72"',1))
change("apps/desktop/src-tauri/tauri.conf.json",lambda s:s.replace('"identifier": "app.durio.desktop.dev"','"identifier": "app.durio.desktop.dev.native72"').replace('"productName": "durio"','"productName": "Durio72"'))
def guarded(s):
    s='mod native72_guard;\n'+s
    s=s.replace('    let handle = app.handle().clone();\n    let launched', '    let handle = app.handle().clone();\n    let checked = native72_guard::before_host(\n        app.path().app_data_dir().map_err(|e| e.to_string())?,\n        app.path().app_cache_dir().map_err(|e| e.to_string())?,\n    )?;\n    let launched',1)
    s=s.replace('        app.path().app_data_dir().map_err(|e| e.to_string()),\n        app.path().app_cache_dir().map_err(|e| e.to_string()),','        Ok(checked.data),\n        Ok(checked.cache),',1)
    return s
change("apps/desktop/src-tauri/src/main.rs",guarded)
shutil.copy2(OUT/"native72_guard.rs",DEST/"apps/desktop/src-tauri/src/native72_guard.rs")
(OUT/"test-shell.patch").write_text(''.join(patches))
(OUT/"test-shell-source-hashes.json").write_text(json.dumps({str(p.relative_to(DEST)):hashlib.sha256(p.read_bytes()).hexdigest() for p in [DEST/x for x in CHANGED if x!="Cargo.lock"]+[DEST/"apps/desktop/src-tauri/src/native72_guard.rs"]},indent=2)+'\n')
print(DEST)
