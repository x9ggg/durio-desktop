// PROTOTYPE (ticket 37) — on-demand LanguageService queries (find references, call hierarchy) on the warm engine and on a fresh engine, compared with the index.
import path from "node:path";
import { createProjectService, createRegistry } from "./host.mjs";
import { now, emit, mem } from "./measure.mjs";

export async function runQueries({ sampleRoot, built, store, n = 8 }) {
  const { services, indexed } = built;
  const svcByName = new Map(services.map((s) => [s.name, s]));
  const rel = (p) => path.relative(sampleRoot, p);
  const symbols = store.topReferencedSymbols(n * 3).filter((s) => svcByName.get(indexed.get(s.path))).slice(0, n);
  const warm = [];
  for (const s of symbols) {
    const svc = svcByName.get(indexed.get(s.path));
    const t0 = now();
    const refs = svc.ls.findReferences(s.path, s.start) ?? [];
    const findMs = now() - t0;
    const lsCount = refs.reduce((a, r) => a + r.references.length, 0);
    const lsFiles = new Set(refs.flatMap((r) => r.references.map((x) => x.fileName))).size;
    const dbRefs = store.refsOfSymbol(s.id);
    let callMs, incoming;
    if (["function", "method", "class", "constructor"].includes(s.kind)) {
      const t1 = now();
      try {
        const items = svc.ls.prepareCallHierarchy(s.path, s.start);
        const item = Array.isArray(items) ? items[0] : items;
        incoming = item ? svc.ls.provideCallHierarchyIncomingCalls(item.file, item.selectionSpan.start).length : undefined;
      } catch (e) { incoming = `error: ${e.message}`; }
      callMs = now() - t1;
    }
    const row = { symbol: s.name, kind: s.kind, file: rel(s.path), line: s.line, findMs, lsRefs: lsCount, lsFiles, dbRefs: dbRefs.length, dbFiles: new Set(dbRefs.map((r) => r.path)).size, callHierarchyMs: callMs, incomingCalls: incoming };
    warm.push(row);
    emit("query", { phase: "warm", ...row });
  }
  // Fresh engine: what an on-demand query costs when no program exists yet (new registry, new LanguageService).
  const fresh = [];
  const byProject = new Map();
  for (const s of symbols) { const p = indexed.get(s.path); if (!byProject.has(p)) byProject.set(p, s); }
  for (const [projectName, s] of byProject) {
    const spec = svcByName.get(projectName).spec;
    const m0 = mem();
    const t0 = now();
    const svc = createProjectService(spec, createRegistry());
    const refs = svc.ls.findReferences(s.path, s.start) ?? [];
    const firstMs = now() - t0;
    const t1 = now();
    svc.ls.findReferences(s.path, s.start);
    const secondMs = now() - t1;
    const row = { project: projectName, symbol: s.name, file: rel(s.path), firstQueryMs: firstMs, secondQueryMs: secondMs, lsRefs: refs.reduce((a, r) => a + r.references.length, 0), rssDeltaMB: (mem().rss - m0.rss) / 2 ** 20 };
    fresh.push(row);
    emit("query", { phase: "fresh", ...row });
  }
  return { warm, fresh };
}
