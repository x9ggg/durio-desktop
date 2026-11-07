// The generic mutation engine does not generate replacements of publication paths.
import { strict as assert } from 'node:assert';
import { spawnSync } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const delivery = dirname(fileURLToPath(import.meta.url));
const root = resolve(delivery, '../../../../..');
const scratch = join(root, 'target/manual-assets-mutants');
mkdirSync(scratch, { recursive: true });
const source = 'scripts/tier-a/runtimeAssets.ts';
const baseline = readFileSync(join(root, source), 'utf8');
const changes = [
  {
    label: 'notice-fixed-download',
    from: 'publishFile(path, (incoming) => download(doc.url, incoming, doc.sha256, doc.label, transport));',
    to: [
      'const temporary = `${path}.download`;',
      '    try {',
      '      download(doc.url, temporary, doc.sha256, doc.label, transport);',
      '      renameSync(temporary, path);',
      '    } catch (error) {',
      '      discardTemporary(temporary, error);',
      '      throw error;',
      '    }',
    ].join('\n'),
    diagnostic: 'NOTICE download changed linked bytes',
  },
  {
    label: 'provenance-direct-write',
    from: [
      "  publishFile(join(sidecars, 'runtime-provenance.json'), (incoming) =>",
      '    writeJson(incoming, {',
      '      schemaVersion: catalog.schemaVersion,',
      '      target: catalog.target,',
      '      archives: selectedArchives(only, catalog),',
      '      documents: selectedDocuments(only, catalog),',
      '    }),',
      '  );',
    ].join('\n'),
    to: [
      "  writeJson(join(sidecars, 'runtime-provenance.json'), {",
      '    schemaVersion: catalog.schemaVersion,',
      '    target: catalog.target,',
      '    archives: selectedArchives(only, catalog),',
      '    documents: selectedDocuments(only, catalog),',
      '  });',
    ].join('\n'),
    diagnostic: 'provenance write changed linked bytes',
  },
];
const records = [];
for (const { label, from, to, diagnostic } of changes) {
  assert.equal(baseline.split(from).length, 2, 'mutation must change one explicit source site');
  const work = mkdtempSync(join(scratch, label + '-'));
  try {
    mkdirSync(join(work, 'scripts'));
    cpSync(join(root, 'scripts/tier-a'), join(work, 'scripts/tier-a'), { recursive: true });
    for (const path of ['apps', 'packages', 'node_modules', 'scripts/fetch-sidecars.mjs'])
      symlinkSync(join(root, path), join(work, path));
    writeFileSync(join(work, source), baseline.replace(from, to));
    const result = spawnSync(process.execPath, [join(delivery, 'mutation-driver.mjs'), 'runtime'], {
      cwd: work,
      encoding: 'utf8',
      timeout: 90000,
    });
    records.push({
      label,
      diagnostic,
      status: result.status,
      signal: result.signal,
      stdout: result.stdout,
      stderr: result.stderr,
    });
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
writeFileSync(join(delivery, 'raw/manual-mutations-2.json'), `${JSON.stringify(records, null, 2)}\n`, { flag: 'wx' });
assert.ok(
  records.every((item) => item.status === 1),
  JSON.stringify(records),
);
