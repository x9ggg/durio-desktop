"""票 48 桌面观察用的合成数据区：从仓库源码取迁移与 P0 夹具 SQL，在指定的临时 HOME 下建立核心库。

用法：python3 -I make-fixture.py REPO HOME {v6|newer}
- v6：P0 记录停在第 6 条迁移（打开时应先快照再升级到 v7）
- newer：在 v6 夹具上把 user_version 设为 99（打开时应拒绝、不写入）
只写入 HOME/Library/Application Support/app.durio.desktop.dev/，HOME 必须在临时目录下。
"""
import pathlib, re, sqlite3, sys

repo, home, kind = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]).resolve(), sys.argv[3]
assert str(home).startswith(("/private/tmp/", "/tmp/", "/private/var/folders/")), home
store = (repo / "apps/desktop/src-tauri/src/store.rs").read_text()
body = store[store.index("const MIGRATIONS: &[&str] = &[") : store.index("];", store.index("const MIGRATIONS"))]
migrations = re.findall(r'"((?:[^"\\]|\\.)*)"', body)
assert len(migrations) == 7, len(migrations)
tests = (repo / "apps/desktop/src-tauri/src/store/startup/tests.rs").read_text()
p0_rows = re.search(r'const P0_ROWS: &str = "(.*?)";', tests, re.S).group(1)

area = home / "Library/Application Support/app.durio.desktop.dev"
area.mkdir(parents=True, exist_ok=False)
conn = sqlite3.connect(area / "core.db")
for sql in migrations[:6]:
    conn.executescript(sql)
conn.executescript(p0_rows)
conn.execute(f"PRAGMA user_version = {6 if kind == 'v6' else 99}")
conn.commit()
conn.close()
print(area / "core.db")
