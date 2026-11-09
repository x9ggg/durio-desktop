import json, os, subprocess, sys, pathlib
root = pathlib.Path(sys.argv[1]); only = sys.argv[2:]
S = 'apps/desktop/src-tauri/src/'
W = 'const USER_WRITE_WINDOW: &str = "requested_at <= ?2 AND coalesce(ended_at, requested_at) >= ?1";'
mutants = [
 ("m01-unended-open-ended", S+"store/review.rs", W, 'const USER_WRITE_WINDOW: &str = "requested_at <= ?2 AND (ended_at IS NULL OR ended_at >= ?1)";'),
 ("m02-unended-dropped", S+"store/review.rs", W, 'const USER_WRITE_WINDOW: &str = "requested_at <= ?2 AND ended_at >= ?1";'),
 ("m03-strict-lower-bound", S+"store/review.rs", W, 'const USER_WRITE_WINDOW: &str = "requested_at <= ?2 AND coalesce(ended_at, requested_at) > ?1";'),
 ("m04-disk-ignored", S+"store/review.rs", "\n                           AND coalesce(json_extract(outcome, '$.disk.sha256') <> base_sha256, 1))", ")"),
 ("m05-missing-disk-proves", S+"store/review.rs", "<> base_sha256, 1))", "<> base_sha256, 0))"),
 ("m06-disk-equal", S+"store/review.rs", "<> base_sha256, 1))", "= base_sha256, 1))"),
]
for name, rel, old, new in mutants:
    if only and name not in only: continue
    path = root/rel; orig = path.read_bytes(); text = orig.decode()
    assert text.count(old) == 1, (name, text.count(old))
    path.write_text(text.replace(old, new))
    try:
        plan = json.loads((root/'mut-plan.json').read_text()); plan['phase'] = 'mutant'
        (root/'mutation'/f'{name}.plan.json').write_text(json.dumps(plan, ensure_ascii=False, indent=1))
        r = subprocess.run(['node','scripts/agent-checks/evidence.mjs','run',f'mutation/{name}.plan.json',f'mutation/{name}'], cwd=root, capture_output=True, text=True)
        print(name, r.stdout.strip()[-200:], flush=True)
    finally:
        path.write_bytes(orig); os.utime(path, None)
        assert path.read_bytes() == orig
