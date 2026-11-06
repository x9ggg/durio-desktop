import { createServer } from 'node:http';
import { appendFileSync, readFileSync } from 'node:fs';
const [configPath, requestsPath] = process.argv.slice(2);
const server = createServer((request, response) => {
  appendFileSync(requestsPath, `${request.url}\n`);
  const config = JSON.parse(readFileSync(configPath, 'utf8'));
  const route = config[request.url] ?? { status: 404, body: '' };
  const bytes = Buffer.from(route.body, 'base64');
  response.writeHead(route.status, {
    'Content-Length': bytes.length + (route.truncatedBytes ?? 0),
    Connection: 'close',
  });
  response.end(bytes);
});
server.listen(0, '127.0.0.1', () => console.log(JSON.stringify({ port: server.address().port })));
process.once('SIGTERM', () => server.close(() => process.exit(0)));
