"""Read only the final Git source delta; never changes gates, sources, runtimes or target."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess


def main():
    args = argparse.ArgumentParser()
    args.add_argument('final_pin')
    args.add_argument('new_report', type=Path)
    options = args.parse_args()
    assert not options.new_report.exists()
    here = Path(__file__).resolve().parent
    reviewed = json.loads((here / 'impact.json').read_text())
    repo = Path(reviewed['fix61_source_root'])
    git = lambda *a: subprocess.check_output(['git', '-C', str(repo), *a])
    final = git('rev-parse', options.final_pin).decode().strip()
    roots = ['apps', 'crates', 'packages', 'scripts', 'Cargo.toml', 'Cargo.lock',
        'package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml']
    actual = set(git('diff', '--name-only', reviewed['source_binding_retained'], final, '--', *roots).decode().splitlines())
    expected = set(reviewed['pending_files'])
    failures = []
    if actual != expected:
        failures.append({'additional_or_missing_product_paths': sorted(actual ^ expected)})
    for name, expected_file in reviewed['pending_files'].items():
        try:
            raw = git('show', final + ':' + name)
        except subprocess.CalledProcessError:
            failures.append({'missing': name})
            continue
        if hashlib.sha256(raw).hexdigest() != expected_file['sha256']:
            failures.append({'source_bytes_changed_since_review': name})
    result = {'state': 'REVIEWED_61_DIFF_MATCHES_FINAL_PIN' if not failures else 'FOCUSED_REVIEW_OR_REBIND_REQUIRED',
        'final_pin': final, 'source_binding_still': reviewed['source_binding_retained'], 'failures': failures,
        'scope': 'a66/a79 only; buffer_gate behavior is unreachable; reachable cfg(test) identity observation was reviewed separately',
        'does_not_change_gate': True, 'does_not_claim_whole_tree_equality': True,
        'rust_or_fixture_run': False, 'shared_target_accessed': False}
    with options.new_report.open('x') as stream:
        stream.write(json.dumps(result, ensure_ascii=False, indent=2) + '\n')
    print(json.dumps(result, ensure_ascii=False))
    return 1 if failures else 0


if __name__ == '__main__':
    raise SystemExit(main())
