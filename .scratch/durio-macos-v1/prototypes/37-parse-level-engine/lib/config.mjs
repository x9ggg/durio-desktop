// PROTOTYPE (ticket 37) — project discovery: configured projects (tsconfig/jsconfig, project references) or an inferred JS project.
import ts from "typescript";
import path from "node:path";
import fs from "node:fs";

export const SKIP_DIRS = new Set(["node_modules", ".git", "dist", "build", "out", "coverage", ".next", ".turbo", ".tsbuild", ".cache"]);

export function loadConfiguredProjects(configPaths) {
  const seen = new Map();
  const order = [];
  const visit = (p) => {
    const abs = path.resolve(p);
    if (seen.has(abs)) return;
    const read = ts.readConfigFile(abs, ts.sys.readFile);
    if (read.error) {
      seen.set(abs, { kind: "configured", name: abs, configPath: abs, error: ts.flattenDiagnosticMessageText(read.error.messageText, "\n"), fileNames: [], options: {} });
      order.push(abs);
      return;
    }
    const parsed = ts.parseJsonConfigFileContent(read.config, ts.sys, path.dirname(abs), undefined, abs);
    const spec = {
      kind: "configured",
      name: abs,
      configPath: abs,
      rootDir: path.dirname(abs),
      fileNames: parsed.fileNames,
      options: parsed.options,
      projectReferences: parsed.projectReferences,
      errors: parsed.errors.map((e) => ts.flattenDiagnosticMessageText(e.messageText, "\n")),
      solution: parsed.fileNames.length === 0 && (parsed.projectReferences?.length ?? 0) > 0,
    };
    seen.set(abs, spec);
    order.push(abs);
    for (const ref of parsed.projectReferences ?? []) visit(ts.resolveProjectReferencePath(ref));
  };
  for (const p of configPaths) visit(p);
  return order.map((p) => seen.get(p));
}

export function findConfigs(root, { names = ["tsconfig.json"], maxDepth = 4 } = {}) {
  const found = [];
  const walk = (dir, depth) => {
    let entries;
    try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
    for (const e of entries) {
      if (e.isDirectory()) {
        if (!SKIP_DIRS.has(e.name) && !e.name.startsWith(".") && depth < maxDepth) walk(path.join(dir, e.name), depth + 1);
      } else if (names.includes(e.name)) found.push(path.join(dir, e.name));
    }
  };
  walk(root, 0);
  return found.sort();
}

export function listSourceFiles(root, { exts = [".ts", ".tsx", ".mts", ".cts", ".js", ".jsx", ".mjs", ".cjs"] } = {}) {
  const files = [];
  const walk = (dir) => {
    let entries;
    try { entries = fs.readdirSync(dir, { withFileTypes: true }); } catch { return; }
    for (const e of entries) {
      const p = path.join(dir, e.name);
      if (e.isDirectory()) { if (!SKIP_DIRS.has(e.name) && e.name !== ".git") walk(p); }
      else if (exts.some((x) => e.name.endsWith(x))) files.push(p);
    }
  };
  walk(root);
  return files.sort();
}

// Mirrors the editor-style inferred project defaults (allowJs, no checkJs) used when a folder has no tsconfig/jsconfig.
export const INFERRED_OPTIONS = {
  allowJs: true, checkJs: false, allowNonTsExtensions: true, allowSyntheticDefaultImports: true,
  jsx: ts.JsxEmit.Preserve, module: ts.ModuleKind.ESNext, moduleResolution: ts.ModuleResolutionKind.Bundler,
  target: ts.ScriptTarget.ES2022, noEmit: true, maxNodeModuleJsDepth: 2, resolveJsonModule: true, skipLibCheck: true,
};

export function inferredProject(root) {
  return { kind: "inferred", name: `inferred:${root}`, configPath: undefined, rootDir: root, fileNames: listSourceFiles(root), options: { ...INFERRED_OPTIONS }, projectReferences: undefined, errors: [], solution: false };
}

export function discoverProjects(root, { configs = [], inferred = false } = {}) {
  if (inferred) return [inferredProject(root)];
  if (configs.length) return loadConfiguredProjects(configs.map((c) => path.resolve(root, c)));
  for (const name of ["tsconfig.json", "jsconfig.json"]) {
    const p = path.join(root, name);
    if (fs.existsSync(p)) return loadConfiguredProjects([p]);
  }
  const found = findConfigs(root);
  if (found.length) return loadConfiguredProjects(found);
  return [inferredProject(root)];
}
