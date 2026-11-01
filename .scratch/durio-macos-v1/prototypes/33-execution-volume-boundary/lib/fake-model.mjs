// PROTOTYPE (ticket 33) — fake upstream model service on loopback (NOT a granted port). Requires the synthetic upstream key.
// Speaks just enough of the Responses API (JSON and SSE) for a one-message turn. Throwaway.
import http from 'node:http';

export function startFakeModel({ upstreamKey, logFile }) {
  const state = { requests: [] };
  const message = { type: 'message', id: 'msg_synthetic_1', status: 'completed', role: 'assistant', content: [{ type: 'output_text', text: 'SYNTHETIC_MODEL_REPLY', annotations: [] }] };
  const usage = { input_tokens: 5, input_tokens_details: { cached_tokens: 0 }, output_tokens: 3, output_tokens_details: { reasoning_tokens: 0 }, total_tokens: 8 };
  const server = http.createServer((req, res) => {
    let body = '';
    req.on('data', (d) => { body += d; });
    req.on('end', () => {
      const authOk = req.headers.authorization === `Bearer ${upstreamKey}`;
      state.requests.push({ ts: new Date().toISOString(), method: req.method, url: req.url, authOk, bodyBytes: body.length, from: req.socket.remotePort });
      if (!authOk) { res.writeHead(401, { 'content-type': 'application/json' }); return res.end(JSON.stringify({ error: { message: 'synthetic upstream: bad key' } })); }
      if (req.method === 'POST' && /\/responses$/.test(req.url)) {
        let stream = false; try { stream = JSON.parse(body).stream === true; } catch {}
        const completed = { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'completed', output: [message], usage };
        if (!stream) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end(JSON.stringify(completed)); }
        res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache' });
        const ev = (type, data) => res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`);
        ev('response.created', { response: { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'in_progress', output: [] } });
        ev('response.output_item.added', { output_index: 0, item: { ...message, status: 'in_progress', content: [] } });
        ev('response.output_text.delta', { item_id: message.id, output_index: 0, content_index: 0, delta: 'SYNTHETIC_MODEL_REPLY' });
        ev('response.output_item.done', { output_index: 0, item: message });
        ev('response.completed', { response: completed });
        return res.end();
      }
      res.writeHead(404, { 'content-type': 'application/json' }); res.end(JSON.stringify({ error: { message: `synthetic upstream: no route ${req.method} ${req.url}` } }));
    });
  });
  return new Promise((resolve) => server.listen(0, '127.0.0.1', () => resolve({ port: server.address().port, state, close: () => new Promise((r) => server.close(() => r())) })));
}
