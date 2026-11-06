from pathlib import Path
import ast, hashlib, json, re, sqlite3, subprocess
ROOT = Path(__file__).resolve().parents[6]
OUT = Path(__file__).resolve().parent / 'synthetic-migrations-2'
OUT.mkdir(exist_ok=False)
def migrations(text):
    body = text.split('const MIGRATIONS: &[&str] = &[', 1)[1].split('];', 1)[0]
    raw = re.findall(r'"(?:[^"\\]|\\.)*"', body)
    return raw, [json.loads(x.replace('\n', r'\n')) for x in raw]
def git_source(ref):
    return subprocess.check_output(['git', 'show', ref+':apps/desktop/src-tauri/src/store.rs'], text=True, cwd=ROOT)
raw, sql = migrations((ROOT / 'apps/desktop/src-tauri/src/store.rs').read_text())
int_raw, _ = migrations(git_source('8810cc9bb2a304d3d4acfd815a26a357221e28e9'))
ticket_raw, _ = migrations(git_source('084229309cff95746755e0ede323e79fe64674ef'))
assert len(sql) == 34 and len(int_raw) == 33 and len(ticket_raw) == 33
assert raw[:33] == int_raw, 'all integration migrations must remain byte-for-byte unchanged'
assert raw[:32] == ticket_raw[:32] and raw[33] == ticket_raw[32]
def statement(conn, batch):
    pending = ''
    for char in batch:
        pending += char
        if char == ';' and sqlite3.complete_statement(pending):
            conn.execute(pending)
            pending = ''
    assert not pending.strip(), repr(pending)
def apply(conn, steps, version):
    conn.execute('BEGIN')
    try:
        for batch in steps:
            statement(conn, batch)
        conn.execute('PRAGMA user_version = '+str(version))
        conn.commit()
    except Exception:
        conn.rollback()
        raise
def logical(conn):
    return {'schema':conn.execute("SELECT type,name,tbl_name,sql FROM sqlite_schema ORDER BY type,name").fetchall(),
            'rows':{name:conn.execute('SELECT * FROM "'+name.replace('"','""')+'"').fetchall() for (name,) in conn.execute("SELECT name FROM sqlite_schema WHERE type='table' ORDER BY name")},
            'version':conn.execute('PRAGMA user_version').fetchone()[0]}
def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()
reports = []
canonical = None
for kind, steps, version in [('shared-32',sql[:32],32), ('canonical-75-33',sql[:33],33), ('fork-72-33',sql[:32]+[sql[33]],33)]:
    path = OUT/(kind+'.db')
    conn = sqlite3.connect(path)
    conn.execute('PRAGMA foreign_keys = ON')
    apply(conn, steps, version)
    conn.execute("INSERT INTO project VALUES ('pre-migration-sentinel', 1)")
    if kind == 'canonical-75-33':
        conn.execute("INSERT INTO price_rule(model_service,model_id,protocol,version,currency,input_per_mtok,cached_input_per_mtok,output_per_mtok,effective_at,note,saved_at) VALUES ('synthetic','m','openai-responses',1,'USD','1.20','0.30','2.40',1,'synthetic-price',1)")
    if kind == 'fork-72-33':
        conn.execute("INSERT INTO project VALUES ('post-fork-migration-sentinel', 2)")
    conn.commit()
    before = logical(conn)
    snapshot = OUT/(kind+'-pre-migration-snapshot.db')
    conn.execute('VACUUM INTO ?', (str(snapshot),))
    snapshot_sha = sha(snapshot)
    try:
        apply(conn, sql[version:], 34)
        outcome = 'upgraded'
    except sqlite3.DatabaseError as e:
        outcome = str(e)
    after = logical(conn)
    if kind == 'fork-72-33':
        assert outcome == 'duplicate column name: process_started', outcome
        assert before == after, 'failed canonical migration must not partially change schema or rows'
        assert conn.execute("SELECT count(*) FROM sqlite_schema WHERE name='price_rule'").fetchone()[0] == 0
    else:
        assert outcome == 'upgraded' and after['version'] == 34
        assert conn.execute("SELECT created_at FROM project WHERE id='pre-migration-sentinel'").fetchone() == (1,)
        if kind == 'canonical-75-33':
            assert conn.execute('SELECT input_per_mtok FROM price_rule').fetchall() == [('1.20',)]
        if canonical is None: canonical = after['schema']
        else: assert canonical == after['schema']
    assert conn.execute('PRAGMA quick_check').fetchall() == [('ok',)]
    conn.close()
    assert sha(snapshot) == snapshot_sha
    saved = sqlite3.connect('file:'+str(snapshot)+'?mode=ro', uri=True)
    assert logical(saved) == before
    assert saved.execute('PRAGMA quick_check').fetchall() == [('ok',)]
    saved.close()
    reports.append({'history':kind,'from':version,'to':34,'outcome':outcome,'logicalUnchanged':before==after,'database':str(path),'sha256':sha(path),'snapshot':str(snapshot),'snapshotSha256':snapshot_sha,'snapshotUnchanged':True})
result={'authority':'synthetic SQLite only; exact merged migration SQL; product CoreStore::open not invoked by this script; no default data accessed', 'order':[{'version':33,'ticket':75,'unchanged':True},{'version':34,'ticket':72,'unchangedSql':True}],'reports':reports}
(OUT/'result.json').write_text(json.dumps(result,ensure_ascii=False,indent=2)+'\n')
print(json.dumps(result,ensure_ascii=False,indent=2))
