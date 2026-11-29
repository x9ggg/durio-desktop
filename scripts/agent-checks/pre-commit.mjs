import fs from 'node:fs/promises';
import path from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { changedFiles, checkDocuments, gitFiles } from './documents.mjs';

// Larger files are build outputs or captured binaries: their bytes stay outside Git and the commit records a SHA-256.
export const MAX_STAGED_BYTES = 10 * 1024 * 1024;
const heavyScript = path.join(path.dirname(fileURLToPath(import.meta.url)), 'heavy.sh');

function oversizedStaged(root, maxBytes) {
  const files = changedFiles(root, true);
  if (!files.length) return [];
  const sizes = execFileSync('git', ['cat-file', '--batch-check=%(objectsize)', '-z'], {
    cwd: root,
    encoding: 'utf8',
    input: files.map((file) => `:${file}\0`).join(''),
  })
    .trim()
    .split('\n')
    .map(Number);
  return files.map((file, index) => ({ file, bytes: sizes[index] })).filter(({ bytes }) => bytes > maxBytes);
}

export function affectsProductChecks(file) {
  return (
    !file.endsWith('.md') && !file.startsWith('.scratch/') && !file.startsWith('docs/') && !file.startsWith('.metrics/')
  );
}

export async function preCommit({
  root,
  runCheck = () => spawnSync(heavyScript, ['pnpm', 'check'], { cwd: root, stdio: 'inherit' }).status,
  maxBytes = MAX_STAGED_BYTES,
}) {
  const staged = gitFiles(root, ['diff', '--cached', '--name-only', '-z']);
  if (!staged.length) return { status: 'SKIP', reason: 'no staged files' };
  const oversized = oversizedStaged(root, maxBytes);
  if (oversized.length)
    return { status: 'FAIL', reason: `staged files exceed ${maxBytes} bytes; commit their SHA-256 instead`, oversized };
  const documents = await checkDocuments({ root, staged: true });
  if (documents.status === 'FAIL') return { status: 'FAIL', documents };
  // Removals also affect builds/tests, although there is no content left to format.
  if (!staged.some(affectsProductChecks))
    return {
      status: documents.status,
      documents,
      checks: documents.checked.length ? 'documents only' : 'no maintained content to check',
    };
  const unstaged = [
    ...gitFiles(root, ['diff', '--name-only', '-z']),
    ...gitFiles(root, ['ls-files', '--others', '--exclude-standard', '-z']),
  ].filter(affectsProductChecks);
  if (unstaged.length)
    return {
      status: 'FAIL',
      documents,
      reason: 'pnpm check reads the working tree; staged code must match it',
      unstaged,
    };
  const exitCode = await runCheck();
  return { status: exitCode === 0 ? 'PASS' : 'FAIL', documents, checks: 'pnpm check', exitCode };
}

export async function installHook(root) {
  let current = '';
  try {
    current = execFileSync('git', ['config', '--get', 'core.hooksPath'], { cwd: root, encoding: 'utf8' }).trim();
  } catch (error) {
    if (error.status !== 1) throw error;
  }
  if (current && current !== '.githooks') throw new Error(`existing core.hooksPath retained: ${current}`);
  const defaultHooks = execFileSync('git', ['rev-parse', '--git-path', 'hooks'], {
    cwd: root,
    encoding: 'utf8',
  }).trim();
  if (!current) {
    const active = (
      await fs.readdir(path.resolve(root, defaultHooks)).catch((error) => {
        if (error.code === 'ENOENT') return [];
        throw error;
      })
    ).filter((name) => !name.endsWith('.sample'));
    if (active.length) throw new Error(`existing hooks retained: ${active.join(', ')}`);
  }
  await fs.chmod(path.join(root, '.githooks', 'pre-commit'), 0o755);
  execFileSync('git', ['config', '--local', 'core.hooksPath', '.githooks'], { cwd: root });
  return {
    status: 'installed',
    hooksPath: '.githooks',
    previousHooksPath: current || null,
    rollback: 'git config --local --unset core.hooksPath',
  };
}

async function main() {
  const root = execFileSync('git', ['rev-parse', '--show-toplevel'], { encoding: 'utf8' }).trim();
  const result = process.argv[2] === '--install' ? await installHook(root) : await preCommit({ root });
  console.log(JSON.stringify(result));
  if (result.status === 'FAIL') process.exitCode = 1;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  main().catch((error) => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
