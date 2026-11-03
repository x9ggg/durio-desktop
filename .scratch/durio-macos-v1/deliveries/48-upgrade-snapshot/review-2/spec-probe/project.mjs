import { readFileSync, writeFileSync } from 'node:fs';
import { viewStartup } from '/Users/nineofour/Durio-desktop/apps/desktop/src/startupView.ts';
for (const mode of ['negative-version', 'empty-readonly']) {
  const path=`/tmp/durio48-spec2-qxha3yy5/${mode}.json`;
  const source=JSON.parse(readFileSync(path,'utf8'));
  const view=viewStartup(source.report);
  writeFileSync(`/tmp/durio48-spec2-qxha3yy5/${mode}-view.json`, JSON.stringify(view,null,2));
  console.log(JSON.stringify({mode,view}));
}
