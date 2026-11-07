"""Pure semantic identity for an exact case; window nonce/time remain raw evidence."""
import hashlib
import json

VOLATILE = {'window_id', 'issued_at_utc', 'expires_at_utc'}


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def semantic_bytes(lease):
    return json.dumps({k:v for k,v in lease.items() if k not in VOLATILE},
        sort_keys=True, separators=(',', ':')).encode()


def validate(lease, scope, scope_sha, binding, fqn, variant, head):
    assert isinstance(lease.get('window_id'), str) and lease['window_id']
    for field in ['issued_at_utc', 'expires_at_utc']:
        assert isinstance(lease.get(field), str) and lease[field]
    assert scope['schema_version'] == 1 and scope['runtime_authorized'] is False
    assert fqn in scope['authorized_fqns'] and variant in scope['authorized_variants']
    assert scope['source_pin'] == binding['static_source_pin']
    for name in ['source', 'runtime', 'tool']:
        assert scope[name+'_manifest_sha256'] == binding[name+'_manifest_sha256']
    assert scope['environment_sha256'] == binding['environment_sha256']
    expected = {key:scope[key] for key in ['source_pin','source_manifest_sha256',
        'runtime_manifest_sha256','tool_manifest_sha256','environment_sha256',
        'authorized_fqns','authorized_variants']}
    expected.update({'runtime_authorized':True,'exclusive_target_window':True,
        'synthetic_tls_scope_resolved':True,'semantic_scope_sha256':scope_sha,'worker_head':head})
    assert {k:v for k,v in lease.items() if k not in VOLATILE} == expected, 'lease semantic identity/scope differs'
    assert head == binding['worker_head']
    return sha(semantic_bytes(lease))
