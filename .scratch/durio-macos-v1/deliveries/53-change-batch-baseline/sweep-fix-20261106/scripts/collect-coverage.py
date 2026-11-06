"""只插桩本包测试 binary，复用本树热 target；通过 llvm-cov 为改动入口测量覆盖。"""
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

root = Path(__file__).resolve().parents[6]
delivery = Path(__file__).resolve().parents[1]
round_name = sys.argv[1] if len(sys.argv) > 1 else None
checks = delivery / 'checks' / round_name if round_name else delivery / 'checks'
plan_root = delivery / 'plans' / round_name if round_name else delivery / 'plans'
baseline_name = 'baseline' if round_name else 'baseline-corrected'
for output in [checks / 'coverage-build-corrected.jsonl', checks / 'coverage-build-corrected.stderr.txt', checks / 'coverage-tests', checks / 'coverage-manifest.json', plan_root / 'coverage.json']:
    if output.exists():
        raise FileExistsError(f'preserve existing coverage evidence: {output}')
env = dict(os.environ, CARGO_TARGET_DIR=str(root / 'target'), CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS='1')
build = ['cargo', 'rustc', '-p', 'durio-desktop', '--bin', 'durio-desktop', '--profile', 'test', '--message-format=json', '--', '-C', 'instrument-coverage']
with (checks / 'coverage-build-corrected.jsonl').open('w') as stdout, (checks / 'coverage-build-corrected.stderr.txt').open('w') as stderr:
    subprocess.run(build, cwd=root, env=env, stdout=stdout, stderr=stderr, check=True)
executables = set()
for line in (checks / 'coverage-build-corrected.jsonl').read_text().splitlines():
    try:
        item = json.loads(line)
    except json.JSONDecodeError:
        continue
    if item.get('reason') == 'compiler-artifact' and item.get('target', {}).get('name') == 'durio-desktop' and item.get('executable'):
        executables.add(item['executable'])
assert len(executables) == 1, executables
binary = executables.pop()
listed = subprocess.check_output([binary, 'a_write_batch_', '--list'], cwd=root, env=env, text=True)
(checks / 'coverage-harness-list.txt').write_text(listed)
assert '2 tests, 0 benchmarks' in listed, listed
coverage = root / 'target/coverage/rust' / ('53-sweep-' + round_name if round_name else '53-sweep')
coverage.mkdir(parents=True, exist_ok=False)
plan = json.loads((plan_root / f'{baseline_name}.json').read_text())
plan['argv'] = ['env', f'LLVM_PROFILE_FILE={coverage}/profile-%p.profraw', f'DURIO_TEST_SUPERVISOR={root}/target/debug/durio-supervisor', binary, 'a_write_batch_', '--color', 'never', '--test-threads', '1']
plan['environment'] += '；cargo rustc 仅插桩 durio-desktop 测试 binary，依赖复用热产物；llvm-cov 导出。'
plan_file = plan_root / 'coverage.json'
plan_file.write_text(json.dumps(plan, ensure_ascii=False, indent=2) + '\n')
subprocess.run(['pnpm', 'check:evidence', 'run', str(plan_file), str(checks / 'coverage-tests')], cwd=root, env=env, check=True)
sysroot = subprocess.check_output(['rustc', '--print', 'sysroot'], env=env, text=True).strip()
llvm = Path(sysroot) / 'lib/rustlib/aarch64-apple-darwin/bin'
profiles = sorted(coverage.glob('*.profraw'))
assert profiles, 'a passing run must produce coverage'
profdata = coverage / 'merged.profdata'
subprocess.run([str(llvm / 'llvm-profdata'), 'merge', '-sparse', *map(str, profiles), '-o', str(profdata)], check=True)
lcov = coverage / 'lcov.info'
with lcov.open('w') as stdout, (checks / 'llvm-cov.stderr.txt').open('w') as stderr:
    subprocess.run([str(llvm / 'llvm-cov'), 'export', binary, f'-instr-profile={profdata}', '-format=lcov'], stdout=stdout, stderr=stderr, check=True)
with (checks / 'coverage.lcov.gz').open('wb') as raw:
    with gzip.GzipFile(filename='', mode='wb', fileobj=raw, mtime=0) as compressed:
        compressed.write(lcov.read_bytes())
manifest = {
    'build': build, 'binary': binary, 'binarySha256': hashlib.sha256(Path(binary).read_bytes()).hexdigest(),
    'coverageScope': plan['expectedTests'], 'profiles': [str(p) for p in profiles],
    'lcov': str(lcov.relative_to(root)), 'lcovSha256': hashlib.sha256(lcov.read_bytes()).hexdigest(),
    'note': '只计入两个真实写前入口覆盖；不声称其他消费者已覆盖。'
}
(checks / 'coverage-manifest.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2) + '\n')
with (checks / 'crapper.txt').open('w') as output:
    subprocess.run(['crapper', '--use-existing-coverage', 'apps/desktop/src-tauri/src/run_manager.rs', 'apps/desktop/src-tauri/src/run_manager/tests.rs'], cwd=root, env=env, stdout=output, stderr=subprocess.STDOUT, check=True)
print(json.dumps(manifest, ensure_ascii=False))
