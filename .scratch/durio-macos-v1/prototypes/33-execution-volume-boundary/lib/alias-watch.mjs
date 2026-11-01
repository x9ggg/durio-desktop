// PROTOTYPE (ticket 33) — alias detection (route decision "D": detection, NOT enforcement). Throwaway.
// A hardlink alias = a name inside the authorized roots whose inode has more names than the authorized roots contain.
import fs from 'node:fs';
import path from 'node:path';

function walk(root, visit) {
  let entries; try { entries = fs.readdirSync(root, { withFileTypes: true }); } catch { return; }
  for (const e of entries) {
    const p = path.join(root, e.name);
    if (e.isSymbolicLink()) continue;
    if (e.isDirectory()) { if (e.name !== 'node_modules' || true) walk(p, visit); continue; }
    if (e.isFile()) { let st; try { st = fs.lstatSync(p); } catch { continue; } visit(p, st); }
  }
}
// names of (dev,ino) inside the authorized roots
export function namesInside(roots, dev, ino) {
  const names = [];
  for (const r of roots) walk(r, (p, st) => { if (st.dev === dev && st.ino === ino) names.push(p); });
  return names;
}
export function classify(roots, p) {
  let st; try { st = fs.lstatSync(p); } catch (e) { return { alias: false, reason: e.code }; }
  if (!st.isFile() || st.nlink <= 1) return { alias: false, nlink: st.nlink };
  const inside = namesInside(roots, st.dev, st.ino);
  return { alias: inside.length < st.nlink, nlink: st.nlink, inside, dev: st.dev, ino: st.ino };
}
export function scanAliases(roots) {
  const found = [];
  for (const r of roots) walk(r, (p, st) => { if (st.nlink > 1) { const c = classify(roots, p); if (c.alias) found.push({ path: p, ...c }); } });
  return found;
}
// Remove the workspace-side name only; the original inode is untouched.
export function removeAlias(p) { const before = fs.lstatSync(p); fs.unlinkSync(p); return { removedAt: new Date().toISOString(), nlinkBefore: before.nlink }; }

export function startAliasWatch({ roots, onAlias }) {
  const watchers = roots.map((root) => fs.watch(root, { recursive: true }, (eventType, filename) => {
    if (!filename) return;
    const p = path.join(root, filename.toString());
    const detectedAt = new Date().toISOString();
    const c = classify(roots, p);
    if (!c.alias) return;
    let removal = null; try { removal = removeAlias(p); } catch (e) { removal = { error: e.code }; }
    onAlias({ path: p, eventType, detectedAt, ...c, ...removal });
  }));
  return { close: () => watchers.forEach((w) => w.close()) };
}
