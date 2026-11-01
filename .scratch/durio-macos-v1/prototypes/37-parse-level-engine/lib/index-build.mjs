// PROTOTYPE (ticket 37) — cold build: one LanguageService per configured project, extraction of every internal source file into the store.
import path from "node:path";
import fs from "node:fs";
import { createProjectService, createRegistry } from "./host.mjs";
import { extractFile } from "./extract.mjs";
import { phase, emit, mem } from "./measure.mjs";

export function makeClassifier(sampleRoot) {
  const real = fs.realpathSync(sampleRoot);
  return (f) => (f.startsWith(real + "/") && !f.includes("/node_modules/") ? "internal" : "external");
}

export async function coldBuild({ sampleRoot, projects, store, progressEvery = 250, dispose = false }) {
  const registry = createRegistry();
  const classify = makeClassifier(sampleRoot);
  const rel = (p) => (p ? path.relative(sampleRoot, p) : p);
  const services = [];
  const indexed = new Map();
  const perProject = [];
  const fileErrors = [];
  for (const spec of projects) {
    const name = (spec.configPath ? rel(spec.configPath.split("#")[0]) + (spec.configPath.includes("#") ? "#" + spec.configPath.split("#")[1] : "") : spec.name);
    if (spec.solution || spec.error) { perProject.push({ name, skipped: spec.error ? "error" : "solution", error: spec.error }); continue; }
    const svc = createProjectService(spec, registry);
    svc.name = name;
    services.push(svc);
    const { result: program, ms: programMs } = await phase("program", () => svc.program(), { project: name });
    const checker = program.getTypeChecker();
    const all = program.getSourceFiles();
    const internal = all.filter((sf) => classify(sf.fileName) === "internal");
    const fresh = internal.filter((sf) => !indexed.has(sf.fileName));
    const counts = { all: all.length, internal: internal.length, external: all.length - internal.length, fresh: fresh.length, dup: internal.length - fresh.length, rootFiles: spec.fileNames.length };
    const { ms: extractMs } = await phase("extract", () => {
      let i = 0;
      for (const sf of fresh) {
        let ex;
        try { ex = extractFile({ program, checker, sourceFile: sf, classify }); }
        catch (e) { fileErrors.push({ file: path.relative(sampleRoot, sf.fileName), error: String(e.message).slice(0, 200) }); emit("file-error", { project: name, file: path.relative(sampleRoot, sf.fileName), error: String(e.message).slice(0, 200) }); continue; }
        ex.size = Buffer.byteLength(sf.text);
        store.replaceFile(ex, { project: name });
        indexed.set(sf.fileName, name);
        if (++i % progressEvery === 0) emit("progress", { project: name, done: i, total: fresh.length, mem: mem() });
      }
    }, { project: name });
    const o = spec.options;
    const unresolvedImports = store.db.prepare("SELECT COUNT(*) n FROM imports i JOIN files f ON f.id = i.file_id WHERE f.project = ? AND i.resolved_file_id IS NULL AND i.ambient = 0").get(name).n;
    perProject.push({ name, programMs, extractMs, counts, errors: spec.errors.slice(0, 5), errorCount: spec.errors.length, options: { allowJs: o.allowJs, checkJs: o.checkJs, composite: o.composite, jsx: o.jsx, module: o.module, moduleResolution: o.moduleResolution, strict: o.strict, paths: o.paths ? Object.keys(o.paths).length : 0 }, references: spec.projectReferences?.length ?? 0, unresolvedImports, memAfter: mem({ gc: true }) });
    if (dispose) { svc.ls.dispose(); services.pop(); emit("disposed", { project: name, mem: mem({ gc: true }) }); }
  }
  return { services, classify, perProject, indexed, registry, fileErrors };
}
