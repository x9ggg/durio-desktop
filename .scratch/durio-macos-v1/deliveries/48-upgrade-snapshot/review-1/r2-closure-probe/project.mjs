import { readFileSync, writeFileSync } from 'node:fs';
const { viewStartup } = await import('/Users/nineofour/Durio-desktop/apps/desktop/src/startupView.ts');
const report = JSON.parse(readFileSync(process.argv[2], 'utf8'));
writeFileSync(process.argv[3], JSON.stringify(viewStartup(report), null, 2));
