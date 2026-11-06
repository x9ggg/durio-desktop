"""Resume retained static assembly; no source regeneration, compiler or fixture."""
import ast
from pathlib import Path

prepare = Path(__file__).resolve().with_name('prepare.py')
text = prepare.read_text()
parsed = ast.parse(text)
constant_names = {'ARCHIVE', 'TREE', 'INT', 'OLD', 'PIN', 'WORKER', 'CONTROL', 'TARGET', 'PYTHON', 'TOOLCHAIN', 'TARGET_FILE', 'FIXTURE_SHA'}
nodes = [node for node in parsed.body if isinstance(node, (ast.Import, ast.ImportFrom, ast.FunctionDef))
    or (isinstance(node, ast.Assign) and any(isinstance(target, ast.Name) and target.id in constant_names for target in node.targets))]
env = {'__file__': str(prepare)}
exec(compile(ast.Module(body=nodes, type_ignores=[]), str(prepare), 'exec'), env)
exec("""
source = json.loads((ARCHIVE / 'source-manifest.json').read_text())
before, after = source['before'], source['after']
scope = json.loads((ARCHIVE / 'scope.json').read_text())
runtime = json.loads((ARCHIVE / 'runtime-manifest.json').read_text())
node = Path(runtime['node_identity']['executable'])
node_version = runtime['node_identity']['version']
metadata = WORKER / '.measurement56'
short_identity = json.loads((ARCHIVE / 'short-tmp-identity.json').read_text())
short = Path(short_identity['path'])
execution_root = ARCHIVE / 'execution-root-1'
old_manifest = json.loads((OLD / 'artifact-manifest.json').read_text())
environment = {'PATH': os.pathsep.join([str(node.parent), str(TOOLCHAIN / 'bin'), '/opt/homebrew/bin', '/opt/homebrew/sbin', '/usr/bin', '/bin', '/usr/sbin', '/sbin']),
    'HOME': os.environ['HOME'], 'TMPDIR': str(short) + '/', 'CARGO_TARGET_DIR': TARGET,
    'CARGO_BUILD_JOBS': '2', 'CARGO_INCREMENTAL': '0', 'RUST_TEST_THREADS': '1',
    'CARGO_NET_OFFLINE': 'true', 'LC_ALL': 'C', 'TZ': 'UTC'}
binding = json.loads((OLD / 'binding.template.json').read_text())
binding.update(state='ACTUAL_BOUND_NOT_RUNTIME_AUTHORIZED', runtime_authorized=False, source_pin=PIN,
    rebind_required=False, worker=str(WORKER), worker_head=None, target_dir=TARGET,
    source_manifest_sha256=sha((metadata / 'source-manifest.json').read_bytes()),
    runtime_manifest_sha256=sha((metadata / 'runtime-manifest.json').read_bytes()),
    short_tmp=str(short), short_tmp_identity=short_identity, environment=environment,
    normal_tool_environment={'HOME': os.environ['HOME']}, root_authorization_path=str(CONTROL / 'root-authorization.json'),
    authorization_archive_root=str(execution_root), synthetic_tls_scope_resolved=False,
    pending=['Normal preparation commit then ignored worker-head seal; no technical runtime dependency remains unbound.',
        'Root later activates stable runtime/synthetic-TLS flags before first baseline and grants one external stage window.'])
""", env)
tail = text[text.index("harness = {'schema_version': 1"):]
exec(compile(tail, str(prepare) + ':retained-tail', 'exec'), env)
