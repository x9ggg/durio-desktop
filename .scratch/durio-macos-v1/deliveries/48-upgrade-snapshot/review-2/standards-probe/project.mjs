import {readFileSync,writeFileSync} from 'node:fs';
import {viewStartup} from './apps/desktop/src/startupView.ts';
const report=JSON.parse(readFileSync(new URL('./report.json',import.meta.url),'utf8'));
const view=viewStartup(report);
writeFileSync(new URL('./view.json',import.meta.url),JSON.stringify(view,null,2));
console.log(JSON.stringify(view));
