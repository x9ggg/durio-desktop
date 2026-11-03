# 手工变异：逐个施加、跑两份测试、还原并 touch；只记录结果，不改其他文件。
import subprocess, sys, os, time
root = sys.argv[1]
M = [
 ('apps/desktop/src/toolchainView.ts', "label: state.busy ? '请稍候…' : '发现工具链'", "label: !state.busy ? '请稍候…' : '发现工具链'"),
 ('apps/desktop/src/toolchainView.ts', "'发现工具链', disabled: state.busy }", "'发现工具链', disabled: false }"),
 ('apps/desktop/src/toolchainView.ts', "    discovery,\n    selection,\n", "    discovery: undefined,\n    selection,\n"),
 ('apps/desktop/src/toolchainView.ts', "    discovery,\n    selection,\n", "    discovery,\n    selection: [],\n"),
 ('apps/desktop/src/toolchainView.ts', "probe: noticeView(loginPathText(discovery))", "probe: noticeView(undefined)"),
 ('apps/desktop/src/toolchainView.ts', "notice: noticeView(state.notice),\n    discovery:", "notice: noticeView(undefined),\n    discovery:"),
 ('apps/desktop/src/modelServiceView.ts', "label: state.busy ? '请稍候…' : '保存设置'", "label: !state.busy ? '请稍候…' : '保存设置'"),
 ('apps/desktop/src/modelServiceView.ts', "'保存设置', disabled: state.busy }", "'保存设置', disabled: false }"),
 ('apps/desktop/src/modelServiceView.ts', "draft: state.draft,", "draft: { ...state.draft, credential: '' },"),
 ('apps/desktop/src/modelServiceView.ts', "keychainService: state.view.keychainService,", "keychainService: '',"),
 ('apps/desktop/src/modelServiceView.ts', "notice: noticeView(state.notice),\n    },", "notice: noticeView(undefined),\n    },"),
 ('apps/desktop/src/modelServiceView.ts', "    saved: view.saved\n", "    saved: !view.saved\n"),
 ('apps/desktop/src/modelServiceView.ts', "${view.saved.revision}（", "${view.saved.savedAt}（"),
 ('apps/desktop/src/modelServiceView.ts', "active: activeLine(view.active),", "active: activeLine({ kind: 'notConfigured' }),"),
 ('apps/desktop/src/modelServiceView.ts', "pending: pendingText(view),", "pending: undefined,"),
 ('apps/desktop/src/modelServiceView.ts', "credentialLine(view.credential,", "credentialLine({ state: 'available' },"),
 ('apps/desktop/src/workspaceView.ts', "className: NOTICE_COLOR[notice?.tone ?? 'ok']", "className: NOTICE_COLOR['ok']"),
 ('apps/desktop/src/workspaceView.ts', "className: NOTICE_COLOR[notice?.tone ?? 'ok']", "className: NOTICE_COLOR[notice?.tone ?? 'err']"),
]
tests = ['src/toolchainView.test.ts', 'src/modelServiceView.test.ts', 'src/workspaceView.test.ts']
for path, old, new in M:
    p = os.path.join(root, path)
    src = open(p, encoding='utf-8').read()
    assert src.count(old) == 1, (path, old)
    open(p, 'w', encoding='utf-8').write(src.replace(old, new))
    try:
        r = subprocess.run(['sidecars/node/bin/node', '--test', *tests], cwd=os.path.join(root, 'apps/desktop'), capture_output=True, text=True)
    finally:
        open(p, 'w', encoding='utf-8').write(src)
        os.utime(p, None)
    failed = [l for l in r.stdout.splitlines() if l.startswith('not ok')]
    print(('KILLED  ' if r.returncode else 'SURVIVED'), f'{path}: {old!r} -> {new!r}')
    for l in failed: print('    ', l)
