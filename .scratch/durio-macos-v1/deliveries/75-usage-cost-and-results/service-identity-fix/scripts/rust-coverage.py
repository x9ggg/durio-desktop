"""复用既有依赖，只插桩实际 host test harness；每一步保留原始输出与输入哈希。"""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path.cwd().resolve()
BASE = Path(__file__).resolve().parents[1]
RAW = ROOT / 'target/coverage/rust-75'
RAW.mkdir(parents=True, exist_ok=False)
os.environ.update(CARGO_TARGET_DIR=str(ROOT / 'target'), CARGO_INCREMENTAL='0', CARGO_BUILD_JOBS='2', RUST_TEST_THREADS='4', RUSTC_WORKSPACE_WRAPPER=str(BASE / 'scripts/instrument-host-test.py'))
common = json.loads((BASE / 'plans/green-prices.json').read_text())
common['inputs'] += [str((BASE / 'scripts/instrument-host-test.py').relative_to(ROOT)), str(Path(__file__).resolve().relative_to(ROOT))]
common['environment'] += '；仅RUSTC_WORKSPACE_WRAPPER插桩durio_desktop --test，依赖保持正常构建；LLVM_PROFILE_FILE指向本树唯一raw目录'

def evidence(plan, name):
    path = BASE / 'plans' / (name + '.json')
    path.write_text(json.dumps(plan, indent=2, ensure_ascii=False) + '\n')
    out = BASE / 'checks' / name
    subprocess.run(['pnpm', 'check:evidence', 'run', str(path), str(out)], cwd=ROOT, check=True)
    assert json.loads((out / 'receipt.json').read_text())['verdict'] == 'PASS'
    return out

compile_plan = dict(common, argv=['cargo', 'test', '-p', 'durio-desktop', '--bin', 'durio-desktop', '--no-run', '--message-format=json'], parser='command', phase='check')
compile_plan.pop('expectedTests')
compiled = evidence(compile_plan, 'coverage-compile')
artifacts = [json.loads(line) for line in (compiled / 'stdout.txt').read_text().splitlines() if line.startswith('{')]
binary = next(Path(item['executable']) for item in artifacts if item.get('reason') == 'compiler-artifact' and item['target']['name'] == 'durio-desktop' and item.get('executable') and item['profile']['test'])
os.environ['LLVM_PROFILE_FILE'] = str(RAW / '%p-%m.profraw')
plan = dict(common, argv=[str(binary), 'prices::tests::', 'store::runs::', 'run_manager::tests::model_policy::a_price_scope_records_the_registered_service_identity_in_run_history', '--color', 'never'])
plan['expectedTests'] += ['store::runs::tests::an_accepted_input_is_one_run_linked_to_its_own_session_task_turn_and_agent_instance', 'run_manager::tests::model_policy::a_price_scope_records_the_registered_service_identity_in_run_history']
evidence(plan, 'coverage-host-tests')
sysroot = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], text=True).strip())
host = next(line.split(': ', 1)[1] for line in subprocess.check_output(['rustc', '-vV'], text=True).splitlines() if line.startswith('host: '))
llvm = sysroot / 'lib/rustlib' / host / 'bin'
raw_files = sorted(RAW.glob('*.profraw'))
assert raw_files
profile = RAW / 'host.profdata'
subprocess.run([str(llvm / 'llvm-profdata'), 'merge', '--sparse', *map(str, raw_files), '-o', str(profile)], check=True)
lcov = ROOT / 'target/coverage/lcov.info'
with lcov.open('wb') as output:
    subprocess.run([str(llvm / 'llvm-cov'), 'export', '--format=lcov', '--instr-profile=' + str(profile), str(binary)], stdout=output, check=True)
shutil.copyfile(lcov, BASE / 'checks/crapper-rust.lcov')
manifest = {'binary': str(binary), 'binarySha256': hashlib.sha256(binary.read_bytes()).hexdigest(), 'lcovSha256': hashlib.sha256(lcov.read_bytes()).hexdigest(), 'rawFiles': [str(p) for p in raw_files], 'profile': str(profile)}
(BASE / 'checks/coverage-manifest.json').write_text(json.dumps(manifest, indent=2) + '\n')
files = ['apps/desktop/src-tauri/src/prices.rs', 'apps/desktop/src-tauri/src/store/prices.rs', 'apps/desktop/src-tauri/src/store/runs.rs', 'apps/desktop/src-tauri/src/run_manager.rs']
with (BASE / 'checks/crapper-rust.txt').open('wb') as output:
    subprocess.run(['crapper', '--use-existing-coverage', *files], stdout=output, stderr=subprocess.STDOUT, check=True)
shutil.copyfile(ROOT / '.metrics/crap.edn', BASE / 'checks/crapper-rust.edn')
