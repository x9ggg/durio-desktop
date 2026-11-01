// PROTOTYPE (ticket 37) — SQLite index store (node:sqlite). One Workspace = one database; rows are derived data and can be rebuilt.
import { DatabaseSync } from "node:sqlite";
import fs from "node:fs";
import path from "node:path";

const SCHEMA = `
CREATE TABLE IF NOT EXISTS files(id INTEGER PRIMARY KEY, path TEXT UNIQUE NOT NULL, kind TEXT, status TEXT, size INTEGER, parse_errors INTEGER, identifiers INTEGER, resolved INTEGER, unresolved INTEGER, project TEXT);
CREATE TABLE IF NOT EXISTS symbols(id INTEGER PRIMARY KEY, file_id INTEGER NOT NULL, start INTEGER NOT NULL, line INTEGER, name TEXT, kind TEXT, exported INTEGER, UNIQUE(file_id, start));
CREATE TABLE IF NOT EXISTS refs(file_id INTEGER NOT NULL, start INTEGER NOT NULL, line INTEGER, symbol_id INTEGER, kind TEXT NOT NULL, cross_file INTEGER, name TEXT);
CREATE INDEX IF NOT EXISTS refs_symbol ON refs(symbol_id);
CREATE INDEX IF NOT EXISTS refs_file ON refs(file_id);
CREATE TABLE IF NOT EXISTS calls(file_id INTEGER NOT NULL, start INTEGER NOT NULL, line INTEGER, caller_id INTEGER, callee_id INTEGER);
CREATE INDEX IF NOT EXISTS calls_callee ON calls(callee_id);
CREATE INDEX IF NOT EXISTS calls_caller ON calls(caller_id);
CREATE TABLE IF NOT EXISTS imports(file_id INTEGER NOT NULL, start INTEGER NOT NULL, line INTEGER, specifier TEXT NOT NULL, resolved_file_id INTEGER, external INTEGER, type_only INTEGER, dynamic INTEGER, via_node_modules INTEGER, ambient INTEGER);
CREATE INDEX IF NOT EXISTS imports_resolved ON imports(resolved_file_id);
CREATE INDEX IF NOT EXISTS imports_file ON imports(file_id);
CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT);
`;

export function kindOfPath(p) {
  if (p.endsWith(".d.ts") || p.endsWith(".d.mts") || p.endsWith(".d.cts")) return "dts";
  const ext = path.extname(p).slice(1);
  return ext || "other";
}

export function openStore(file, { fresh = true } = {}) {
  if (fresh) for (const s of ["", "-wal", "-shm"]) fs.rmSync(file + s, { force: true });
  const db = new DatabaseSync(file);
  db.exec("PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF; PRAGMA temp_store=MEMORY;");
  db.exec(SCHEMA);
  const st = {
    fileUpsert: db.prepare("INSERT INTO files(path, kind, status, project) VALUES(?, ?, ?, ?) ON CONFLICT(path) DO UPDATE SET kind = excluded.kind, status = CASE WHEN files.status = 'indexed' THEN files.status ELSE excluded.status END, project = COALESCE(excluded.project, files.project) RETURNING id, status"),
    fileIndexed: db.prepare("UPDATE files SET status = 'indexed', size = ?, parse_errors = ?, identifiers = ?, resolved = ?, unresolved = ?, project = ? WHERE id = ?"),
    symbolUpsert: db.prepare("INSERT INTO symbols(file_id, start, line, name, kind, exported) VALUES(?, ?, ?, ?, ?, ?) ON CONFLICT(file_id, start) DO UPDATE SET line = excluded.line, name = excluded.name, kind = excluded.kind, exported = excluded.exported RETURNING id"),
    delRefs: db.prepare("DELETE FROM refs WHERE file_id = ?"),
    delCalls: db.prepare("DELETE FROM calls WHERE file_id = ?"),
    delImports: db.prepare("DELETE FROM imports WHERE file_id = ?"),
    insRef: db.prepare("INSERT INTO refs(file_id, start, line, symbol_id, kind, cross_file, name) VALUES(?, ?, ?, ?, ?, ?, ?)"),
    insCall: db.prepare("INSERT INTO calls(file_id, start, line, caller_id, callee_id) VALUES(?, ?, ?, ?, ?)"),
    insImport: db.prepare("INSERT INTO imports(file_id, start, line, specifier, resolved_file_id, external, type_only, dynamic, via_node_modules, ambient) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?)"),
    meta: db.prepare("INSERT INTO meta(key, value) VALUES(?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value"),
  };
  const fileIds = new Map();
  const symbolIds = new Map();

  const fileId = (p, { status, project } = {}) => {
    const cached = fileIds.get(p);
    if (cached !== undefined && status !== "indexed") return cached;
    const row = st.fileUpsert.get(p, kindOfPath(p), status ?? "pending", project ?? null);
    fileIds.set(p, row.id);
    return row.id;
  };
  const symbolId = (s) => {
    const k = `${s.file}\0${s.start}`;
    const cached = symbolIds.get(k);
    if (cached !== undefined && s.kind === undefined) return cached;
    const fid = fileId(s.file, { status: s.external ? "external" : "pending" });
    const row = st.symbolUpsert.get(fid, s.start, s.line ?? null, s.name ?? null, s.kind ?? "other", s.exported ? 1 : 0);
    symbolIds.set(k, row.id);
    return row.id;
  };

  function replaceFile(ex, { project } = {}) {
    db.exec("BEGIN");
    try {
      const fid = fileId(ex.path, { status: "indexed", project });
      st.delRefs.run(fid); st.delCalls.run(fid); st.delImports.run(fid);
      for (const s of ex.symbols.values()) symbolId(s);
      for (const r of ex.refs) st.insRef.run(fid, r.start, r.line, r.symbol ? symbolId(r.symbol) : null, r.kind, r.crossFile ? 1 : 0, r.kind === "unresolved" ? r.name : null);
      for (const c of ex.calls) st.insCall.run(fid, c.start, c.line, c.caller ? symbolId(c.caller) : null, c.callee ? symbolId(c.callee) : null);
      for (const i of ex.imports) st.insImport.run(fid, i.start, i.line, i.specifier, i.resolved ? fileId(i.resolved, { status: i.external ? "external" : "pending" }) : null, i.external == null ? null : i.external ? 1 : 0, i.typeOnly ? 1 : 0, i.dynamic ? 1 : 0, i.viaNodeModules == null ? null : i.viaNodeModules ? 1 : 0, i.ambient ? 1 : 0);
      st.fileIndexed.run(ex.size ?? null, ex.parseErrors, ex.identifiers, ex.resolved, ex.unresolved, project ?? null, fid);
      db.exec("COMMIT");
    } catch (e) { db.exec("ROLLBACK"); throw e; }
  }

  const count = (sql, ...a) => db.prepare(sql).get(...a).n;
  function stats() {
    return {
      files: count("SELECT COUNT(*) n FROM files"),
      filesIndexed: count("SELECT COUNT(*) n FROM files WHERE status = 'indexed'"),
      filesExternal: count("SELECT COUNT(*) n FROM files WHERE status = 'external'"),
      filesPending: count("SELECT COUNT(*) n FROM files WHERE status = 'pending'"),
      symbols: count("SELECT COUNT(*) n FROM symbols"),
      refs: count("SELECT COUNT(*) n FROM refs"),
      refsCrossFile: count("SELECT COUNT(*) n FROM refs WHERE cross_file = 1"),
      refsUnresolved: count("SELECT COUNT(*) n FROM refs WHERE kind = 'unresolved'"),
      defs: count("SELECT COUNT(*) n FROM refs WHERE kind = 'def'"),
      calls: count("SELECT COUNT(*) n FROM calls"),
      callsResolved: count("SELECT COUNT(*) n FROM calls WHERE callee_id IS NOT NULL"),
      imports: count("SELECT COUNT(*) n FROM imports"),
      importsInternal: count("SELECT COUNT(*) n FROM imports WHERE external = 0"),
      importsExternal: count("SELECT COUNT(*) n FROM imports WHERE external = 1"),
      importsInternalViaNodeModules: count("SELECT COUNT(*) n FROM imports WHERE external = 0 AND via_node_modules = 1"),
      importsUnresolved: count("SELECT COUNT(*) n FROM imports WHERE resolved_file_id IS NULL AND ambient = 0"),
      importsAmbient: count("SELECT COUNT(*) n FROM imports WHERE ambient = 1"),
      sourceBytes: db.prepare("SELECT COALESCE(SUM(size), 0) n FROM files WHERE status = 'indexed'").get().n,
      parseErrorFiles: count("SELECT COUNT(*) n FROM files WHERE parse_errors > 0"),
      byKind: db.prepare("SELECT kind, COUNT(*) files, SUM(identifiers) identifiers, SUM(resolved) resolved, SUM(unresolved) unresolved, SUM(parse_errors > 0) parse_error_files FROM files WHERE status = 'indexed' GROUP BY kind").all(),
    };
  }
  function checkpoint() { db.exec("PRAGMA wal_checkpoint(TRUNCATE)"); }
  function sizeOnDisk() {
    checkpoint();
    let total = 0;
    for (const s of ["", "-wal", "-shm"]) { try { total += fs.statSync(file + s).size; } catch {} }
    return total;
  }
  // Variant that keeps definitions and cross-file references only (local references are recomputable on demand).
  function writeCrossOnlyVariant(outFile) {
    for (const s of ["", "-wal", "-shm"]) fs.rmSync(outFile + s, { force: true });
    checkpoint();
    db.exec(`ATTACH DATABASE '${outFile.replace(/'/g, "''")}' AS v`);
    db.exec(`
      CREATE TABLE v.files AS SELECT * FROM files;
      CREATE TABLE v.symbols AS SELECT * FROM symbols;
      CREATE UNIQUE INDEX v.symbols_key ON symbols(file_id, start);
      CREATE TABLE v.refs AS SELECT * FROM refs WHERE kind IN ('def', 'decl') OR cross_file = 1;
      CREATE INDEX v.refs_symbol ON refs(symbol_id); CREATE INDEX v.refs_file ON refs(file_id);
      CREATE TABLE v.calls AS SELECT * FROM calls;
      CREATE INDEX v.calls_callee ON calls(callee_id); CREATE INDEX v.calls_caller ON calls(caller_id);
      CREATE TABLE v.imports AS SELECT * FROM imports;
      CREATE INDEX v.imports_resolved ON imports(resolved_file_id); CREATE INDEX v.imports_file ON imports(file_id);
      DETACH DATABASE v;`);
    let total = 0;
    for (const s of ["", "-wal", "-shm"]) { try { total += fs.statSync(outFile + s).size; } catch {} }
    return total;
  }
  function dependentsOf(p) {
    return db.prepare("SELECT DISTINCT f.path FROM imports i JOIN files f ON f.id = i.file_id JOIN files t ON t.id = i.resolved_file_id WHERE t.path = ? AND f.path != ?").all(p, p).map((r) => r.path);
  }
  function topDependedFiles(n) {
    return db.prepare("SELECT t.path, COUNT(DISTINCT i.file_id) deps FROM imports i JOIN files t ON t.id = i.resolved_file_id WHERE t.status = 'indexed' GROUP BY t.path ORDER BY deps DESC LIMIT ?").all(n);
  }
  function topReferencedSymbols(n) {
    return db.prepare("SELECT s.id, f.path, s.start, s.line, s.name, s.kind, COUNT(*) refs, SUM(r.cross_file) cross_refs FROM refs r JOIN symbols s ON s.id = r.symbol_id JOIN files f ON f.id = s.file_id WHERE f.status = 'indexed' AND s.exported = 1 AND r.kind IN ('ref', 'write') GROUP BY s.id ORDER BY cross_refs DESC LIMIT ?").all(n);
  }
  function refsOfSymbol(id) { return db.prepare("SELECT f.path, r.start, r.kind FROM refs r JOIN files f ON f.id = r.file_id WHERE r.symbol_id = ?").all(id); }
  function setMeta(k, v) { st.meta.run(k, typeof v === "string" ? v : JSON.stringify(v)); }
  function close() { try { checkpoint(); } catch {} db.close(); }
  return { db, file, replaceFile, stats, sizeOnDisk, writeCrossOnlyVariant, dependentsOf, topDependedFiles, topReferencedSymbols, refsOfSymbol, setMeta, close };
}
