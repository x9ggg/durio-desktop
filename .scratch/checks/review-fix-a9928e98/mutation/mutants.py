import json, os, subprocess, sys, pathlib
root = pathlib.Path(sys.argv[1]); only = sys.argv[2:] 
S = 'apps/desktop/src-tauri/src/'
mutants = [
 ("m01-dangling-check", S+"file_tools.rs", "if unresolved.is_some_and(|at| at.symlink_metadata().is_ok()) {", "if false && unresolved.is_some_and(|at| at.symlink_metadata().is_ok()) {"),
 ("m02-redaction-check", S+"file_tools.rs", "(redactor.redact(&real) == real).then_some(real)", "Some(real)"),
 ("m03-unknown-op-skipped", S+"store/review.rs", "            _ => return None,\n        }\n    }\n    Some(targets)", "            _ => {}\n        }\n    }\n    Some(targets)"),
 ("m05-writefailed-dropped", S+"store/review.rs", "\n                        OR json_extract(outcome, '$.outcome') = 'writeFailed')", ")"),
 ("m06-literal-parent", S+"store/review.rs", "real_dir(root, parent).ok()", "Some(root.join(parent))"),
 ("m07-no-root-fallback", S+"store/review.rs", "paths.unwrap_or_else(|| vec![root.to_path_buf()])", "paths.unwrap_or_default()"),
 ("m08-no-early-retention", S+"host.rs", "        // 持有数据区的启动先清理日志，再做之后任何可能失败的准备：失败时诊断窗口仍持有数据区（票 74）。\n        crate::diagnostics::maintain_retention(&area);\n", ""),
 ("m09-prune-stops", S+"diagnostics.rs", "failed.get_or_insert(error);", "return Err(error);"),
 ("m10-endpoint-no-trim", S+"model_service.rs", "let path = url.path().trim_end_matches('/').to_owned();", "let path = url.path().to_owned();"),
 ("m11-same-purpose-any", S+"model_service.rs", "Endpoint::parse(stored).is_ok_and(|other| other.purpose() == self.purpose())", "Endpoint::parse(stored).is_ok()"),
 ("m12-never-rotate", S+"diagnostics.rs", "if file.metadata()?.len().saturating_add(adding) <= MAX_LOG_BYTES {", "if true || file.metadata()?.len().saturating_add(adding) <= MAX_LOG_BYTES {"),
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
