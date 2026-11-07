import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { createServer } from '../../../../../apps/desktop/node_modules/vite/dist/node/index.js';

const app = resolve('apps/desktop');
const fixture = await readFile(new URL('./rename-fixture.mjs', import.meta.url), 'utf8');
const html = '<!doctype html><title>Monaco host handoff fixture</title><main id="editor" style="width:860px;height:500px"></main><script type="module" src="/__editor-handoff.mjs"></script>';
const vite = await createServer({
  root: app,
  configFile: false,
  cacheDir: resolve(process.argv[2]),
  server: { host: '127.0.0.1', port: 0, strictPort: true },
  plugins: [{
    name: 'handoff-fixture',
    resolveId(id) {
      if (id === '/__editor-handoff.mjs') return resolve(app, '__editor-handoff.mjs');
    },
    load(id) {
      if (id === resolve(app, '__editor-handoff.mjs')) return fixture;
    },
    configureServer(server) {
      server.middlewares.use('/__editor-handoff.html', (_request, response) => {
        response.setHeader('Content-Type', 'text/html');
        response.end(html);
      });
    },
  }],
});
await vite.listen();
const { port } = vite.httpServer.address();
console.log(`http://127.0.0.1:${port}/__editor-handoff.html`);
process.once('SIGTERM', async () => {
  await vite.close();
  process.exit(0);
});
