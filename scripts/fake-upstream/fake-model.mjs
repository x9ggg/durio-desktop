// 测试用假上游模型服务（只监听回环，只接受合成凭证）。源自原型 33 的 lib/fake-model.mjs（原文件保留为历史证据），
// 票 44 补充：完整请求正文与头的捕获、可控故障场景、累计 usage 诱饵事件。只覆盖 Responses API 的单条文本回复。
//
// 场景由请求正文中的标记选择：`durio-fake:<场景>`。
//   ok（默认）   SSE：created → in_progress（带部分 usage 的累计快照）→ 文本增量 → completed（最终 usage）
//   http-error   HTTP 500，JSON 错误体
//   no-usage     正常完成，但任何事件都不带 usage
//   stream-cut   发出文本增量后直接断开连接，没有 completed
//   echo-key     HTTP 400，错误体回显收到的 Authorization（用于验证错误路径的脱敏）
import http from 'node:http';

export const SCENARIOS = ['http-error', 'no-usage', 'stream-cut', 'echo-key'];

const message = {
  type: 'message',
  id: 'msg_synthetic_1',
  status: 'completed',
  role: 'assistant',
  content: [{ type: 'output_text', text: 'SYNTHETIC_MODEL_REPLY', annotations: [] }],
};
const usage = {
  input_tokens: 5,
  input_tokens_details: { cached_tokens: 0 },
  output_tokens: 3,
  output_tokens_details: { reasoning_tokens: 0 },
  total_tokens: 8,
};
const partialUsage = { input_tokens: 5, output_tokens: 1, total_tokens: 6 };

/** 不返回正常回复的请求：认证失败、未知路由与 HTTP 错误场景。返回 [状态码, 错误体]。 */
function refusal(req, scenario, authOk) {
  if (!authOk) return [401, { error: { message: 'synthetic upstream: bad key' } }];
  if (!(req.method === 'POST' && /\/responses$/.test(req.url))) {
    return [404, { error: { message: `synthetic upstream: no route ${req.method} ${req.url}` } }];
  }
  if (scenario === 'http-error')
    return [500, { error: { type: 'server_error', message: 'synthetic upstream failure' } }];
  if (scenario === 'echo-key') {
    return [400, { error: { message: `synthetic upstream rejected credential ${req.headers.authorization}` } }];
  }
  return undefined;
}

function completedResponse(scenario) {
  const final = scenario === 'no-usage' ? {} : { usage };
  return { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'completed', output: [message], ...final };
}

function wantsStream(body) {
  try {
    return JSON.parse(body).stream === true;
  } catch {
    return false;
  }
}

function streamReply(res, scenario) {
  res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache' });
  const ev = (type, data, flushed) =>
    res.write(`event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`, flushed);
  const inProgress = { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'in_progress', output: [] };
  ev('response.created', { response: inProgress });
  ev('response.in_progress', {
    response: scenario === 'no-usage' ? inProgress : { ...inProgress, usage: partialUsage },
  });
  ev('response.output_item.added', { output_index: 0, item: { ...message, status: 'in_progress', content: [] } });
  const delta = { item_id: message.id, output_index: 0, content_index: 0, delta: 'SYNTHETIC_MODEL_REPLY' };
  // 断流：等已发出的事件真正写出后再断开连接，对端能收到断开前的事件。
  if (scenario === 'stream-cut') return ev('response.output_text.delta', delta, () => res.socket.destroy());
  ev('response.output_text.delta', delta);
  ev('response.output_item.done', { output_index: 0, item: message });
  ev('response.completed', { response: completedResponse(scenario) });
  return res.end();
}

export function startFakeModel({ upstreamKey }) {
  const state = { requests: [] };
  const json = (res, status, value) => {
    res.writeHead(status, { 'content-type': 'application/json' });
    res.end(JSON.stringify(value));
  };
  const server = http.createServer((req, res) => {
    let body = '';
    req.on('data', (d) => {
      body += d;
    });
    req.on('end', () => {
      // 测试观察接口：回读已捕获的请求，本身不计入捕获。
      if (req.method === 'GET' && req.url === '/__fake/requests') return json(res, 200, state.requests);
      const authOk = req.headers.authorization === `Bearer ${upstreamKey}`;
      const scenario = SCENARIOS.find((name) => body.includes(`durio-fake:${name}`)) ?? 'ok';
      state.requests.push({
        ts: new Date().toISOString(),
        method: req.method,
        url: req.url,
        authOk,
        headers: { ...req.headers },
        body,
        bodyBytes: body.length,
        scenario,
        from: req.socket.remotePort,
      });
      const refused = refusal(req, scenario, authOk);
      if (refused) return json(res, ...refused);
      if (!wantsStream(body)) return json(res, 200, completedResponse(scenario));
      return streamReply(res, scenario);
    });
  });
  return new Promise((resolve) =>
    server.listen(0, '127.0.0.1', () =>
      resolve({
        port: server.address().port,
        state,
        usage,
        close: () => new Promise((r) => server.close(() => r())),
      }),
    ),
  );
}
