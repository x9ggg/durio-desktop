from pathlib import Path
import subprocess, json, hashlib, os, stat, datetime, sys

base = Path('/Users/nineofour/.codex/worktrees')
integration = base / 'durio-p1-remaining/Durio-desktop'
original = base / 'durio-p1-fix-50-child-report/Durio-desktop'
prefix = '.scratch/durio-macos-v1/deliveries/50-edit-and-save/'
out = Path(__file__).parent
names = ['durio-p1-fix-68-requirement-view', 'durio-p1-fix-71-usage-metrics',
         'durio-p1-fix-75-service-prices', 'durio-p1-fix-64-session', 'durio-p1-fix-59-group-eperm']
rules = '/*\n!/' + prefix + '\n'

def git(root, *args, data=None):
    return subprocess.run(['git', '-C', str(root), *args], input=data, capture_output=True, check=True).stdout

def meta(path):
    s = path.lstat()
    return dict(dev=s.st_dev, inode=s.st_ino, mode=s.st_mode, uid=s.st_uid,
                nlink=s.st_nlink, size=s.st_size, mtimeNs=s.st_mtime_ns, ctimeNs=s.st_ctime_ns)

def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def save(path, value):
    with path.open('w') as f:
        json.dump(value, f, ensure_ascii=False, separators=(',', ':'))
        f.write('\n'); f.flush(); os.fsync(f.fileno())
    assert json.loads(path.read_text()) == value

def handles(root):
    result = subprocess.run(['/usr/sbin/lsof', '-n', '-P', '+D', str(root / prefix)], capture_output=True)
    assert result.returncode == 1 and not result.stdout

def free():
    s = os.statvfs(integration)
    return s.f_bavail * s.f_frsize

def prepare():
    assert not (out / 'plan.json').exists()
    assert git(integration, 'rev-parse', '--show-object-format').strip() == b'sha1'
    head = git(integration, 'rev-parse', 'HEAD').decode().strip()
    preserved = {}
    plans = []
    for name in names:
        root = base / name / 'Durio-desktop'
        assert not git(root, 'status', '--porcelain=v1')
        candidate = git(root, 'rev-parse', 'HEAD').decode().strip()
        git(integration, 'merge-base', '--is-ancestor', candidate, head)
        sparse = subprocess.run(['git', '-C', str(root), 'config', '--get', 'core.sparseCheckout'], capture_output=True)
        assert sparse.stdout.strip() in (b'', b'false')
        entries = {}
        for row in git(root, 'ls-files', '-s', '-z').split(b'\0'):
            if row:
                info, path = row.split(b'\t', 1)
                mode, blob, stage = info.decode().split()
                assert stage == '0'
                entries[path.decode()] = dict(mode=mode, blob=blob)
        selected = {p: e for p, e in entries.items() if p.startswith(prefix)}
        physical = {str(p.relative_to(root)) for p in (root / prefix).rglob('*') if p.is_file() or p.is_symlink()}
        assert selected and physical == set(selected)
        handles(root)
        targets = []
        for path, entry in selected.items():
            m = meta(root / path)
            assert stat.S_ISREG(m['mode']) and m['nlink'] == 1
            raw = (root / path).read_bytes()
            assert hashlib.sha1(b'blob ' + str(len(raw)).encode() + b'\0' + raw).hexdigest() == entry['blob']
            digest = hashlib.sha256(raw).hexdigest()
            key = (path, entry['blob'])
            if key not in preserved:
                copies = []
                for source in (integration, original):
                    sm = meta(source / path)
                    assert stat.S_ISREG(sm['mode']) and sha(source / path) == digest
                    if source == integration:
                        assert sm['mode'] == m['mode']
                    copies.append(dict(path=str(source / path), metadata=sm, sha256=digest))
                preserved[key] = copies
            targets.append(dict(path=path, git=entry, metadata=m, sha256=digest, preserved=preserved[key]))
        protected = {p: meta(root / p) for p in entries if not p.startswith(prefix) and os.path.lexists(root / p)}
        manifest = dict(root=str(root), head=candidate, indexTree=git(root, 'write-tree').decode().strip(),
                        targets=targets, protectedTrackedMetadata=protected,
                        allocatedBytes=sum((root / p).stat().st_blocks * 512 for p in selected))
        filename = name + '-before.json'
        save(out / filename, manifest)
        plans.append(dict(name=name, before=filename, sha256=sha(out / filename),
                          files=len(targets), allocatedBytes=manifest['allocatedBytes']))
    save(out / 'plan.json', dict(integrationHead=head, at=datetime.datetime.now(datetime.timezone.utc).isoformat(),
                                rules=rules, prefix=prefix, targets=plans, freeBytes=free()))
    print(json.dumps(plans))

def apply():
    plan = json.loads((out / 'plan.json').read_text())
    assert git(integration, 'rev-parse', 'HEAD').decode().strip() == plan['integrationHead']
    results = []
    for item in plan['targets']:
        assert sha(out / item['before']) == item['sha256']
        before = json.loads((out / item['before']).read_text())
        root = Path(before['root'])
        assert not git(root, 'status', '--porcelain=v1')
        assert git(root, 'rev-parse', 'HEAD').decode().strip() == before['head']
        handles(root)
        for t in before['targets']:
            assert meta(root / t['path']) == t['metadata'] and sha(root / t['path']) == t['sha256']
            for p in t['preserved']:
                assert meta(Path(p['path'])) == p['metadata'] and sha(Path(p['path'])) == p['sha256']
        save(out / (item['name'] + '-preapply.json'), dict(head=before['head'], freeBytes=free()))
        result = subprocess.run(['git', '-C', str(root), 'sparse-checkout', 'set', '--no-cone', '--stdin'],
                                input=plan['rules'].encode(), capture_output=True)
        (out / (item['name'] + '-stdout.txt')).write_bytes(result.stdout)
        (out / (item['name'] + '-stderr.txt')).write_bytes(result.stderr)
        assert result.returncode == 0
        assert not git(root, 'status', '--porcelain=v1')
        assert git(root, 'rev-parse', 'HEAD').decode().strip() == before['head']
        assert git(root, 'write-tree').decode().strip() == before['indexTree']
        assert all(not os.path.lexists(root / t['path']) for t in before['targets'])
        for path, metadata in before['protectedTrackedMetadata'].items():
            assert meta(root / path) == metadata, path
        for t in before['targets']:
            for p in t['preserved']:
                assert meta(Path(p['path'])) == p['metadata'] and sha(Path(p['path'])) == p['sha256']
        result = dict(name=item['name'], head=before['head'], indexTree=before['indexTree'],
                      removedMaterializations=len(before['targets']), protectedTracked=len(before['protectedTrackedMetadata']),
                      preservedCopiesVerified=True, freeBytes=free())
        save(out / (item['name'] + '-after.json'), result); results.append(result)
    save(out / 'result.json', dict(targets=results, freeBytes=free(),
                                  note='Volume change includes concurrent activity; not a claim of net physical bytes reclaimed.'))
    print(json.dumps(results))

{'prepare': prepare, 'apply': apply}[sys.argv[1]]()
