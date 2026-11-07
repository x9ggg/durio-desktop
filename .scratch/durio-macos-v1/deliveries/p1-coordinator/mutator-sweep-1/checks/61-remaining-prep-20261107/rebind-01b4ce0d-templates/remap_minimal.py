"""Pure byte locators for the pending #61 product mapping; no compiler/native parser/runtime.

The strict four-space function boundary is cross-checked against all 20 archived function
SHA values. Any unexpected layout or ambiguous anchor refuses mapping. A later real worker
must remap again after measurement-only observations are applied; product offsets are not
fixture offsets. No site here grants execution or changes a measurement verdict.
"""

import hashlib
import re

RM = 'apps/desktop/src-tauri/src/run_manager.rs'
FILES = 'apps/desktop/src-tauri/src/run_manager/files.rs'
PAUSE = 'apps/desktop/src-tauri/src/run_manager/pause.rs'

SPECS = [
    ('rm52', RM, 'receive_tool', 'f.step > 0', '>', '>=', len('f.step ')),
    ('rm53', RM, 'receive_tool', 'f.step > 0', '0', '1', len('f.step > ')),
    ('rm54', RM, 'receive_tool', 'slot.insert(ToolLife::default());\n                    Some(true)', 'true', 'false', len('slot.insert(ToolLife::default());\n                    Some(')),
    ('rm55', RM, 'receive_tool', 'Entry::Occupied(_) => Some(false)', 'false', 'true', len('Entry::Occupied(_) => Some(')),
    ('rm56', RM, 'receive_tool', 'Some(true) => drop(tokio::spawn', 'true', 'false', len('Some(')),
    ('rm57', RM, 'receive_tool', 'Some(false) => eprintln!', 'false', 'true', len('Some(')),
    ('rm88', RM, 'owns_output', '!outputs.iter().any', '!', '', 0),
    ('rm89', RM, 'owns_output', 'o == blob_id', '==', '!=', len('o ')),
    ('r27', FILES, 'track_file_call', 'in_step: true', 'true', 'false', len('in_step: ')),
    ('r28', FILES, 'buffer_gate', 'Some(&key.0)', '0', '1', len('Some(&key.')),
    ('r29', FILES, 'buffer_gate', 'self.refuse_for_gap(&key.0', '0', '1', len('self.refuse_for_gap(&key.')),
    ('r31', FILES, 'remember_read', 'call.reads && ok', '&&', '||', len('call.reads ')),
    ('r35', FILES, 'hand_back', 'call.in_step = false', 'false', 'true', len('call.in_step = ')),
    ('r36', FILES, 'end_waiting_file_calls', 'key.0 == run_id', '0', '1', len('key.')),
    ('r37', FILES, 'end_waiting_file_calls', 'key.0 == run_id', '==', '!=', len('key.0 ')),
    ('r38', FILES, 'end_waiting_file_calls', 'key.0 == run_id && tool.file', '&&', '||', len('key.0 == run_id ')),
    ('r39', FILES, 'end_waiting_file_calls', '!call.in_step', '!', '', 0),
    ('r40', PAUSE, 'until_result_may_go', '!self.pause_holds(&key.0)', '!', '', 0),
    ('r41', PAUSE, 'until_result_may_go', '!self.pause_holds(&key.0)', '0', '1', len('!self.pause_holds(&key.')),
    ('r42', PAUSE, 'until_result_may_go', 'self.end_file_call(&key.0', '0', '1', len('self.end_file_call(&key.')),
]


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def function(raw, name):
    pattern = rb'(?m)^    (?P<item>(?:pub(?:\([^)]+\))?\s+)?(?:async\s+)?fn ' + re.escape(name.encode()) + rb')\s*\('
    found = list(re.finditer(pattern, raw))
    if len(found) != 1:
        raise ValueError((name, 'non-unique function boundary', len(found)))
    start = found[0].start('item')
    close = raw.find(b'\n    }\n', found[0].end())
    if close < 0:
        raise ValueError((name, 'unexpected function layout'))
    end = close + len(b'\n    }')
    return start, end, raw[start:end]


def active_point(raw, spec):
    ledger_id, path, form, anchor, token, replacement, offset = spec
    start, end, body = function(raw, form)
    if body.count(anchor.encode()) != 1:
        raise ValueError((ledger_id, 'non-unique source anchor'))
    low = start + body.index(anchor.encode()) + offset
    high = low + len(token.encode())
    if raw[low:high] != token.encode():
        raise ValueError((ledger_id, 'source token differs'))
    changed = raw[:low] + replacement.encode() + raw[high:]
    return {
        'ledger_id': ledger_id, 'file': path, 'form': form, 'anchor': anchor,
        'token_offset_in_anchor': offset, 'original_token': token,
        'replacement_token': replacement, 'byte_range': [low, high],
        'line': raw[:low].count(b'\n') + 1,
        'function_byte_range': [start, end],
        'original_function_sha256': sha(body),
        'mutant_function_sha256': sha(function(changed, form)[2]),
        'original_file_sha256': sha(raw), 'mutant_file_sha256': sha(changed),
        'mapping_layer': 'pending-product-source-before-measurement-observations',
        'state': 'ACTIVE_NOT_MEASURED', 'runtime_authorized': False,
    }


def map_points(sources):
    rows = []
    for spec in SPECS:
        ledger_id, path, form, anchor, token, replacement, offset = spec
        if ledger_id != 'r29':
            rows.append(active_point(sources[path], spec))
            continue
        start, end, body = function(sources[path], form)
        if anchor.encode() in body or body.count(b'self.not_started_for_gap(key, tool_call_id, redactor,') != 1:
            raise ValueError('r29 retirement not supported by actual caller source')
        rows.append({
            'ledger_id': 'r29', 'file': path, 'form': form,
            'state': 'RETIRED_NOT_K', 'retired_anchor': anchor,
            'original_token': token, 'replacement_token': replacement,
            'byte_range': None, 'line': None,
            'function_byte_range': [start, end],
            'current_function_sha256': sha(body),
            'current_file_sha256': sha(sources[path]),
            'replacement': 'delegate to existing shared not_started_for_gap helper',
            'not_reassigned_to_helper_k': True, 'runtime_authorized': False,
        })
    if len(rows) != 20 or sum(row['state'] == 'ACTIVE_NOT_MEASURED' for row in rows) != 19:
        raise ValueError('unexpected original-site accounting')
    return rows


def reuse_key(fqn, argv, source_inputs, runtime_manifest_sha, environment, cwd,
              compiler_identity, binary_identity, fixture_identity):
    """Explicit dimensions for a coordinator to compare; this does not approve reuse."""
    return {'fqn': fqn, 'argv': argv, 'source_inputs': source_inputs,
            'runtime_manifest_sha256': runtime_manifest_sha, 'environment': environment,
            'cwd': cwd, 'compiler_identity': compiler_identity,
            'binary_identity': binary_identity, 'fixture_identity': fixture_identity}
