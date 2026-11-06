#!/usr/bin/env node
// Fixed official runtime archives and extracted file hashes; never trust --version as provenance.
import { parseArgs } from 'node:util';
import { join, resolve } from 'node:path';
import { fetchRuntimes, repository, verifyRuntimes } from './tier-a/runtimeAssets.ts';

try {
  const { values } = parseArgs({
    options: {
      'verify-only': { type: 'boolean', default: false },
      sidecars: { type: 'string', default: join(repository, 'apps/desktop/sidecars') },
      only: { type: 'string' },
    },
  });
  const sidecars = resolve(values.sidecars);
  if (values['verify-only']) verifyRuntimes(sidecars, values.only);
  else fetchRuntimes(sidecars, values.only);
  console.log(`verified pinned runtimes at ${sidecars}`);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
