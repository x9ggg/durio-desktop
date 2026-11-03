import re, subprocess, sys, os
W = "/Users/nineofour/.codex/worktrees/durio-p1-sweep/Durio-desktop"
BASE = "d8b8edea"
rows = []
for line in open(sys.argv[1]).read().splitlines()[6:]:
    m = re.match(r'^(\S+)\s+(\S+)\s+(\d+)\s+([\d.]+)%\s+([\d.]+)\s*$', line)
    if not m: continue
    name, ns, cc, cov, crap = m.groups()
    if float(crap) < 8 or "::tests" in ns: continue
    rows.append((name, ns, int(cc), cov, float(crap)))
crate_dir = {"durio_desktop": "apps/desktop/src-tauri/src", "durio_protocol": "crates/protocol/src",
             "durio_supervisor": "crates/supervisor/src", "durio_platform": "crates/platform/src"}
def candidates(ns):
    parts = ns.split("::")
    base = crate_dir[parts[0]]
    mods = parts[1:]
    out = []
    # try longest module path first, last segment may be a type
    for k in range(len(mods), -1, -1):
        p = "/".join(mods[:k])
        fs = [f"{base}/{p}.rs", f"{base}/{p}/mod.rs"] if p else [f"{base}/main.rs", f"{base}/lib.rs"]
        for f in fs:
            if os.path.exists(f"{W}/{f}"): out.append((f, mods[k:]))
        if out: return out
    return out
def end_of(lines, i):
    depth = 0; started = False
    for j in range(i, len(lines)):
        for ch in lines[j]:
            if ch == "{": depth += 1; started = True
            elif ch == "}": depth -= 1
        if started and depth == 0: return j
    return i
print("| 函数 | 文件:行 | CC | 覆盖 | CRAP | d8b8edea 后提交（新→旧） | 归属 |")
print("|---|---|---|---|---|---|---|")
for name, ns, cc, cov, crap in rows:
    cands = candidates(ns)
    hits = []
    for f, rest in cands:
        lines = open(f"{W}/{f}").read().split("\n")
        for i, l in enumerate(lines):
            if name == "from":
                if re.search(r'impl From<.*> for ' + rest[0] + r'\b', l): hits.append((f, i))
            elif re.search(r'^\s*(pub(\([a-z]+\))?\s+)?(async\s+)?(const\s+)?fn\s+' + re.escape(name) + r'\b', l):
                # skip test modules: crude check, ignore lines after '#[cfg(test)]' mod tests
                hits.append((f, i))
    # drop hits inside cfg(test) mod tests block
    def in_tests(f, i):
        lines = open(f"{W}/{f}").read().split("\n")
        for k in range(i, -1, -1):
            if re.match(r'^mod tests\b|^mod tests\s*\{', lines[k]): return True
        return False
    hits = [h for h in hits if not in_tests(*h)]
    if len(hits) != 1:
        print(f"| {name} | {ns} ?? {hits} | {cc} | {cov}% | {crap} | 需人工定位 | |"); continue
    f, i = hits[0]
    lines = open(f"{W}/{f}").read().split("\n")
    s, e = i + 1, end_of(lines, i) + 1
    log = subprocess.run(["git", "log", "-s", "--format=%h %s", f"-L{s},{e}:{f}", f"{BASE}..HEAD"], cwd=W, capture_output=True, text=True).stdout.strip().splitlines()
    log = [l for l in log if l.strip()]
    if log:
        allh = subprocess.run(["git", "log", "-s", "--format=%h", f"-L{s},{e}:{f}"], cwd=W, capture_output=True, text=True).stdout.split()
        oldest = allh[-1] if allh else ""
        added = subprocess.run(["git", "merge-base", "--is-ancestor", oldest, BASE], cwd=W).returncode != 0
        tag = "P1 新增" if added else "P1 修改"
    else:
        tag = "未改动"
    print(f"| {ns}::{name} | {f}:{s}-{e} | {cc} | {cov}% | {crap} | {'<br>'.join(log) or '—'} | {tag} |")
