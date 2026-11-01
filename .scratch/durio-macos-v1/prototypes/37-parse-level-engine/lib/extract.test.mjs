import { test } from "node:test";
import assert from "node:assert/strict";
import path from "node:path";
import { discoverProjects } from "./config.mjs";
import { createProjectService, createRegistry } from "./host.mjs";
import { extractFile } from "./extract.mjs";

const here = path.dirname(new URL(import.meta.url).pathname);
const fixture = (name) => path.join(here, "..", "fixtures", name);

function build(root, opts) {
  const projects = discoverProjects(root, opts).filter((p) => !p.solution && !p.error);
  const registry = createRegistry();
  const classify = (f) => (f.startsWith(root + "/") && !f.includes("/node_modules/") ? "internal" : "external");
  return projects.map((spec) => {
    const svc = createProjectService(spec, registry);
    const program = svc.program();
    const checker = program.getTypeChecker();
    const files = new Map();
    for (const sf of program.getSourceFiles()) if (classify(sf.fileName) === "internal") files.set(path.basename(sf.fileName), extractFile({ program, checker, sourceFile: sf, classify }));
    return { spec, svc, program, files };
  });
}

test("mini: references resolve to the declaring file and same-name locals stay separate", () => {
  const root = fixture("mini");
  const [{ files }] = build(root);
  const a = files.get("a.ts"), b = files.get("b.ts"), c = files.get("c.ts");
  const fooDef = a.refs.find((r) => r.name === "foo" && r.kind === "def");
  assert.ok(fooDef, "a.ts defines foo");
  const fooRefsInB = b.refs.filter((r) => r.name === "foo" && r.kind === "ref");
  assert.equal(fooRefsInB.length, 3, "import specifier + two calls");
  for (const r of fooRefsInB) { assert.equal(r.symbol.file, path.join(root, "a.ts")); assert.equal(r.symbol.start, fooDef.start); assert.equal(r.crossFile, true); }
  const fooInC = c.refs.filter((r) => r.name === "foo");
  assert.ok(fooInC.every((r) => r.symbol.file === path.join(root, "c.ts")), "c.ts foo never points at a.ts");
  assert.equal(b.unresolved, 0);
  assert.equal(b.parseErrors, 0);
});

test("mini: call edges are function-level and imports resolve to files", () => {
  const root = fixture("mini");
  const [{ files }] = build(root);
  const a = files.get("a.ts"), b = files.get("b.ts");
  const fooDef = a.refs.find((r) => r.name === "foo" && r.kind === "def");
  const mainDef = b.refs.find((r) => r.name === "main" && r.kind === "def");
  const edges = b.calls.filter((c) => c.callee && c.callee.file === path.join(root, "a.ts") && c.callee.start === fooDef.start);
  assert.equal(edges.length, 2, "main calls foo twice");
  assert.ok(edges.every((e) => e.caller.start === mainDef.start && e.caller.file === path.join(root, "b.ts")));
  const grow = b.calls.find((c) => c.callee?.name === "grow");
  assert.ok(grow, "method call resolves to Widget.grow");
  const ctor = b.calls.find((c) => c.callee?.name === "Widget");
  assert.ok(ctor, "new Widget() resolves to the class");
  assert.equal(b.imports.length, 1);
  assert.equal(b.imports[0].resolved, path.join(root, "a.ts"));
  assert.equal(b.imports[0].external, false);
});

test("mini: an import of an ambient module is external (ambient), not unresolved", () => {
  const root = fixture("mini");
  const [{ files }] = build(root);
  const d = files.get("d.ts");
  assert.equal(d.imports.length, 1);
  assert.equal(d.imports[0].ambient, true);
  assert.equal(d.imports[0].external, true);
  assert.equal(d.imports[0].resolved, undefined);
  assert.equal(d.unresolved, 0, "v resolves to the ambient declaration");
});

test("refs: project references load the referenced project and resolve to its source files", () => {
  const root = fixture("refs");
  const projects = discoverProjects(root);
  assert.equal(projects.length, 3, "solution + two leaves");
  assert.equal(projects[0].solution, true);
  const built = build(root);
  assert.equal(built.length, 2);
  const b = built.find((p) => p.spec.configPath.includes("packages/b"));
  const bIndex = b.files.get("index.ts");
  const sharedRefs = bIndex.refs.filter((r) => r.name === "shared");
  assert.ok(sharedRefs.length >= 2);
  for (const r of sharedRefs) assert.equal(r.symbol.file, path.join(root, "packages/a/src/index.ts"), "redirected to source, not dist/*.d.ts");
  assert.equal(bIndex.unresolved, 0);
  const viaPackage = bIndex.imports.find((i) => i.specifier === "pkg-a");
  assert.equal(viaPackage.resolved, path.join(root, "packages/a/src/index.ts"), "package-name import resolved through node_modules symlink + types=dist/*.d.ts is redirected to the referenced project's source");
  assert.equal(viaPackage.external, false, "a workspace package inside the sample is internal even though resolution went through node_modules");
  assert.equal(viaPackage.viaNodeModules, true);
  const pkgRefs = bIndex.refs.filter((r) => r.name === "sharedViaPackage" || (r.name === "shared" && r.line === 2));
  assert.ok(pkgRefs.length >= 2 && pkgRefs.every((r) => r.symbol?.file === path.join(root, "packages/a/src/index.ts")), "identifiers imported via the package name resolve to the source declaration");
});

test("js: jsconfig project resolves CommonJS require/module.exports references", () => {
  const root = fixture("js");
  const [{ files }] = build(root);
  const app = files.get("app.js"), util = files.get("util.js");
  const helperDef = util.refs.find((r) => r.name === "helper" && r.kind === "def");
  assert.ok(helperDef);
  const helperRefs = app.refs.filter((r) => r.name === "helper" && r.kind === "ref");
  assert.ok(helperRefs.length >= 2, "two calls resolve");
  assert.ok(helperRefs.every((r) => r.symbol.file === path.join(root, "util.js") && r.symbol.start === helperDef.start));
  assert.equal(app.imports[0].resolved, path.join(root, "util.js"));
  assert.ok(app.calls.some((c) => c.callee?.name === "helper" && c.caller?.name === "run"));
});
