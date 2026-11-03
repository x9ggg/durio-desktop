// 测试用假上游模型服务（只监听回环，只接受合成凭证）。源自原型 33 的 lib/fake-model.mjs（原文件保留为历史证据），
// 票 44 补充：完整请求正文与头的捕获、可控故障场景、累计 usage 诱饵事件。只覆盖 Responses API 的单条文本回复。
//
// 场景由请求正文中的标记选择：`durio-fake:<场景>`。
//   ok（默认）   SSE：created → in_progress（带部分 usage 的累计快照）→ 文本增量 → completed（最终 usage）
//   http-error   HTTP 500，JSON 错误体
//   no-usage     正常完成，但任何事件都不带 usage
//   stream-cut   发出文本增量后直接断开连接，没有 completed
//   echo-key     HTTP 400，错误体与 `x-synthetic-echo` 头回显收到的 Authorization（用于验证错误路径的脱敏）
//   echo-key-stream  SSE 正常完成，但头值、头名、一个事件名与回复文本都回显收到的 Authorization；
//                回复文本的那一帧在凭证中间分两次写出，跨传输块（用于验证流式路径的脱敏）；
//                媒体类型写作 `Text/Event-Stream; charset=utf-8`（大小写不敏感）
//   sse-empty    SSE 头之后只有一条注释，随即正常结束（首帧前 EOF）
//   sse-half     发出文本增量后写出半个事件帧，随即正常结束（不是断开连接）
//
// 票 45 补充 shell 工具往返（见 TOOL_SCENARIOS）：请求里没有工具结果时，以 SSE 提出一次 `bash` 工具调用
// （call_id 为 `call_synthetic_<场景>`）；后续请求必须以同一 call_id 带回符合该场景预期的工具结果，
// 才返回该场景的最终回复，否则 HTTP 400。每个请求捕获它带回的工具结果（`toolResult`）。
import http from 'node:http';
import https from 'node:https';

/** shell 工具场景：提出的命令、可接受的工具结果、接受后的最终回复。命令只在临时 Workspace 内读写标记文件。 */
export const TOOL_SCENARIOS = {
  'shell-ok': {
    command: 'echo ran >> durio-ran.log; cat durio-marker.txt; pwd; env',
    accepts: (output) => output.includes('DURIO_WORKSPACE_MARKER'),
    reply: 'SYNTHETIC_TOOL_REPLY',
  },
  'shell-fail': {
    command: 'echo SYNTHETIC_STDERR >&2; exit 3',
    accepts: (output) => output.includes('SYNTHETIC_STDERR') && /exited with code 3/.test(output),
    reply: 'SYNTHETIC_TOOL_FAILURE_SEEN',
  },
  'shell-long': {
    command: 'seq 1 3000',
    accepts: (output) => output.includes('3000') && output.includes('Showing lines'),
    reply: 'SYNTHETIC_LONG_OUTPUT_SEEN',
  },
  // 不会正常结束的命令：用于停止与监督器断开；任何结果都不被接受。
  'shell-slow': {
    command: 'echo ran >> durio-ran.log; echo $$ > durio-shell.pid; sleep 30',
    accepts: () => false,
    reply: 'SYNTHETIC_UNREACHABLE',
  },
  // 运行到 Workspace 出现 durio-go 后以 5 退出：测试据此控制命令何时自然结束；任何结果都不被接受。
  'shell-gated': {
    command: 'echo $$ > durio-shell.pid; while [ ! -e durio-go ]; do sleep 0.02; done; echo SYNTHETIC_EXITED; exit 5',
    accepts: () => false,
    reply: 'SYNTHETIC_UNREACHABLE',
  },
};

export const SCENARIOS = [
  ...Object.keys(TOOL_SCENARIOS),
  'http-error',
  'no-usage',
  'stream-cut',
  'echo-key-stream',
  'echo-key',
  'sse-empty',
  'sse-half',
];

const messageWith = (text) => ({
  type: 'message',
  id: 'msg_synthetic_1',
  status: 'completed',
  role: 'assistant',
  content: [{ type: 'output_text', text, annotations: [] }],
});
const message = messageWith('SYNTHETIC_MODEL_REPLY');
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
  if (!(req.method === 'POST' && new URL(req.url, 'http://fake').pathname.endsWith('/responses'))) {
    return [404, { error: { message: `synthetic upstream: no route ${req.method} ${req.url}` } }];
  }
  if (scenario === 'http-error')
    return [500, { error: { type: 'server_error', message: 'synthetic upstream failure' } }];
  if (scenario === 'echo-key') {
    return [400, { error: { message: `synthetic upstream rejected credential ${req.headers.authorization}` } }];
  }
  return undefined;
}

function completedResponse(scenario, output = message) {
  const final = scenario === 'no-usage' ? {} : { usage };
  return { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'completed', output: [output], ...final };
}

/** 请求带回的工具结果（Responses 的 function_call_output）；没有则为 undefined。 */
function toolResultOf(body) {
  try {
    const item = (JSON.parse(body).input ?? []).find((i) => i.type === 'function_call_output');
    return item && { callId: item.call_id, output: String(item.output) };
  } catch {
    return undefined;
  }
}

const callIdOf = (scenario) => `call_synthetic_${scenario}`;
const functionCall = (scenario) => ({
  type: 'function_call',
  id: 'fc_synthetic_1',
  call_id: callIdOf(scenario),
  name: 'bash',
  arguments: JSON.stringify({ command: TOOL_SCENARIOS[scenario].command }),
  status: 'completed',
});

/** 首轮：以事件流提出一次 bash 调用。 */
function proposeCall(res, scenario) {
  const call = functionCall(scenario);
  res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache' });
  const inProgress = { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'in_progress', output: [] };
  res.write(frame('response.created', { response: inProgress }));
  res.write(
    frame('response.output_item.added', { output_index: 0, item: { ...call, arguments: '', status: 'in_progress' } }),
  );
  res.write(
    frame('response.function_call_arguments.delta', { item_id: call.id, output_index: 0, delta: call.arguments }),
  );
  res.write(
    frame('response.function_call_arguments.done', { item_id: call.id, output_index: 0, arguments: call.arguments }),
  );
  res.write(frame('response.output_item.done', { output_index: 0, item: call }));
  res.write(frame('response.completed', { response: completedResponse(scenario, call) }));
  res.end();
}

/** 工具场景的请求：首轮提出调用；带回结果时核对 call_id 与内容，符合才给最终回复。返回 [状态码, 错误体] 表示拒绝。 */
function toolTurn(res, scenario, result) {
  const expected = TOOL_SCENARIOS[scenario];
  if (!result) return proposeCall(res, scenario);
  if (result.callId !== callIdOf(scenario) || !expected.accepts(result.output)) {
    const message = `synthetic upstream: tool result missing or not matching ${callIdOf(scenario)}`;
    res.writeHead(400, { 'content-type': 'application/json' });
    return res.end(JSON.stringify({ error: { message } }));
  }
  return textStream(res, scenario, expected.reply);
}

function wantsStream(body) {
  try {
    return JSON.parse(body).stream === true;
  } catch {
    return false;
  }
}

const frame = (type, data) => `event: ${type}\ndata: ${JSON.stringify({ type, ...data })}\n\n`;

/** 回显凭证的完整流：头、事件名、回复文本（该帧在凭证中间分两次写出）。 */
function echoStream(res, authorization) {
  // 事件流的媒体类型大小写不敏感（RFC 9110）；头名里也带着凭证。
  res.writeHead(200, {
    'content-type': 'Text/Event-Stream; charset=utf-8',
    'x-synthetic-echo': authorization,
    [`x-key-${authorization.replace(/^Bearer /, '')}`]: '1',
  });
  const reply = messageWith(`echo ${authorization}`);
  const inProgress = { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'in_progress', output: [] };
  res.write(frame('response.created', { response: inProgress }));
  res.write(`event: synthetic.echo ${authorization}\ndata: {"type":"synthetic.echo"}\n\n`);
  res.write(
    frame('response.output_item.added', { output_index: 0, item: { ...reply, status: 'in_progress', content: [] } }),
  );
  const delta = frame('response.output_text.delta', {
    item_id: reply.id,
    output_index: 0,
    content_index: 0,
    delta: reply.content[0].text,
  });
  const cut = delta.indexOf(authorization) + 'Bearer '.length + 8;
  res.write(delta.slice(0, cut));
  setTimeout(() => {
    res.write(delta.slice(cut));
    res.write(frame('response.output_item.done', { output_index: 0, item: reply }));
    res.write(frame('response.completed', { response: completedResponse('echo-key-stream', reply) }));
    res.end();
  }, 30);
}

function streamReply(res, scenario, authorization) {
  if (scenario === 'echo-key-stream') return echoStream(res, authorization);
  return textStream(res, scenario, 'SYNTHETIC_MODEL_REPLY');
}

function textStream(res, scenario, text) {
  const reply = messageWith(text);
  res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-cache' });
  if (scenario === 'sse-empty') return res.end(': keep-alive\n\n');
  const ev = (type, data, flushed) => res.write(frame(type, data), flushed);
  const inProgress = { id: 'resp_synthetic', object: 'response', created_at: 0, status: 'in_progress', output: [] };
  ev('response.created', { response: inProgress });
  ev('response.in_progress', {
    response: scenario === 'no-usage' ? inProgress : { ...inProgress, usage: partialUsage },
  });
  ev('response.output_item.added', { output_index: 0, item: { ...reply, status: 'in_progress', content: [] } });
  const delta = { item_id: reply.id, output_index: 0, content_index: 0, delta: text };
  // 断流：等已发出的事件真正写出后再断开连接，对端能收到断开前的事件。
  if (scenario === 'stream-cut') return ev('response.output_text.delta', delta, () => res.socket.destroy());
  ev('response.output_text.delta', delta);
  if (scenario === 'sse-half') return res.end('event: response.output_text.delta\ndata: {"delta":"TRUNC');
  ev('response.output_item.done', { output_index: 0, item: reply });
  ev('response.completed', { response: completedResponse(scenario, reply) });
  return res.end();
}

/** 在 127.0.0.1 的 `port` 上监听，交回实际端口；端口被占用等错误时拒绝。 */
function listen(server, port) {
  return new Promise((resolve, reject) => {
    server.once('error', reject);
    server.listen(port, '127.0.0.1', () => resolve(server.address().port));
  });
}

/**
 * 以 `handle` 起 http 监听（`port`，不给时由系统分配；被占用时拒绝，不换端口），给出 `tls` 时另开 https
 * 监听；交回实际端口与关闭方法。
 */
function serve(handle, tls, port) {
  const servers = [http.createServer(handle), ...(tls ? [https.createServer(tls, handle)] : [])];
  const [plain, ...secure] = servers;
  const listening = [listen(plain, port), ...secure.map((server) => listen(server, 0))];
  return Promise.all(listening).then(([httpPort, tlsPort]) => ({
    port: httpPort,
    ...(tlsPort && { tlsPort }),
    close: () => Promise.all(servers.map((server) => new Promise((r) => server.close(() => r())))).then(() => {}),
  }));
}

/**
 * `tls`（PEM 证书与私钥）给出时，另开一个 https 监听，与 http 监听共用同一处理与捕获状态。
 * `port` 指定 http 监听端口（不给时由系统分配）；端口被占用时拒绝，不换到别的端口。
 */
export function startFakeModel({ upstreamKey, tls, port }) {
  const state = { requests: [] };
  const json = (res, status, value, headers = {}) => {
    res.writeHead(status, { 'content-type': 'application/json', ...headers });
    res.end(JSON.stringify(value));
  };
  const handle = (req, res) => {
    let body = '';
    req.on('data', (d) => {
      body += d;
    });
    req.on('end', () => {
      // 测试观察接口：回读已捕获的请求，本身不计入捕获。
      if (req.method === 'GET' && req.url === '/__fake/requests') return json(res, 200, state.requests);
      const authOk = req.headers.authorization === `Bearer ${upstreamKey}`;
      const scenario = SCENARIOS.find((name) => body.includes(`durio-fake:${name}`)) ?? 'ok';
      const toolResult = toolResultOf(body);
      state.requests.push({
        ts: new Date().toISOString(),
        method: req.method,
        url: req.url,
        authOk,
        headers: { ...req.headers },
        body,
        bodyBytes: body.length,
        scenario,
        ...(toolResult && { toolResult }),
        from: req.socket.remotePort,
      });
      const refused = refusal(req, scenario, authOk);
      if (refused) return json(res, ...refused, { 'x-synthetic-echo': req.headers.authorization });
      if (Object.hasOwn(TOOL_SCENARIOS, scenario)) return toolTurn(res, scenario, toolResult);
      if (!wantsStream(body)) return json(res, 200, completedResponse(scenario));
      return streamReply(res, scenario, req.headers.authorization);
    });
  };
  return serve(handle, tls, port).then((listening) => ({ ...listening, state, usage }));
}
