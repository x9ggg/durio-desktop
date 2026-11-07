import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { startFakeModel } from './fake-model.mjs';

const KEY = 'synthetic-upstream-key';

async function post(port, body, key = KEY, path = '/v1/responses') {
  const response = await fetch(`http://127.0.0.1:${port}${path}`, {
    method: 'POST',
    headers: { authorization: `Bearer ${key}`, 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  // 逐块读取：断流时保留断开前已收到的内容。
  let text = '';
  const chunks = [];
  const decoder = new TextDecoder();
  try {
    for await (const chunk of response.body) {
      const piece = decoder.decode(chunk, { stream: true });
      chunks.push(piece);
      text += piece;
    }
  } catch (e) {
    text += `\nREAD_ERROR ${e.cause?.code ?? e}`;
  }
  return { status: response.status, headers: response.headers, text, chunks };
}

function sseEvents(text) {
  return text
    .split('\n\n')
    .filter(Boolean)
    .map((block) =>
      JSON.parse(
        block
          .split('\n')
          .find((l) => l.startsWith('data: '))
          .slice(6),
      ),
    );
}

const ask = (text) => ({ model: 'fake', stream: true, input: [{ role: 'user', content: text }] });

test('captures the full request body and headers it actually received', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const body = ask('hello');
    await post(fake.port, body);
    const [captured] = fake.state.requests;
    assert.equal(captured.body, JSON.stringify(body));
    assert.equal(captured.headers.authorization, `Bearer ${KEY}`);
    assert.equal(captured.scenario, 'ok');
  } finally {
    await fake.close();
  }
});

// 票 70：凭证轮换的合成场景——同一假上游接受逗号分隔的几把合成凭证，其他的仍是 401。
test('accepts each of several comma-separated synthetic keys and refuses any other', async () => {
  const fake = await startFakeModel({ upstreamKey: `${KEY},${KEY}-rotated` });
  try {
    const statuses = [];
    for (const key of [KEY, `${KEY}-rotated`, `${KEY}-other`, `${KEY},${KEY}-rotated`]) {
      statuses.push((await post(fake.port, ask('hello'), key)).status);
    }
    assert.deepEqual(statuses, [200, 200, 401, 401]);
    assert.deepEqual(
      fake.state.requests.map((r) => r.authOk),
      [true, true, false, false],
    );
  } finally {
    await fake.close();
  }
});

test('the default stream ends with response.completed whose usage is final, after a cumulative decoy', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const { status, text } = await post(fake.port, ask('hello'));
    const events = sseEvents(text);
    assert.equal(status, 200);
    assert.equal(events.at(-1).type, 'response.completed');
    assert.deepEqual(events.at(-1).response.usage, fake.usage);
    const decoy = events.find((e) => e.type === 'response.in_progress');
    assert.ok(decoy.response.usage, 'an intermediate event carries a partial usage snapshot');
    assert.notDeepEqual(decoy.response.usage, fake.usage);
  } finally {
    await fake.close();
  }
});

test('票 71: the late-usage stream repeats its completion, then revises it and reports usage once more', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const events = sseEvents((await post(fake.port, ask('durio-fake:late-usage'))).text);
    const first = events.findIndex((e) => e.type === 'response.completed');
    assert.deepEqual(events[first].response.usage, fake.usage, 'the first completion carries the real usage');
    const after = events.slice(first + 1);
    assert.deepEqual(
      after.map((e) => e.type),
      ['response.completed', 'response.completed', 'response.in_progress'],
    );
    assert.deepEqual(after[0], events[first], 'an exact repeat');
    assert.deepEqual(after[1].response.usage, { output_tokens: 4, total_tokens: 9 });
    assert.deepEqual(after[2].response.usage, { output_tokens: 6 });
  } finally {
    await fake.close();
  }
});

test('a wrong key is refused', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const { status } = await post(fake.port, ask('hello'), 'wrong');
    assert.equal(status, 401);
    assert.equal(fake.state.requests[0].authOk, false);
  } finally {
    await fake.close();
  }
});

test('the fake can report a redirect and keep an unauthenticated destination request observable', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const url = `http://127.0.0.1:${fake.port}/v1`;
    const body = JSON.stringify(ask('synthetic redirect body'));
    const redirected = await fetch(`${url}/redirect-308-1/responses`, {
      method: 'POST',
      headers: { authorization: `Bearer ${KEY}` },
      redirect: 'manual',
      body,
    });
    assert.equal(redirected.status, 308);
    assert.equal(redirected.headers.get('location'), 'https://127.0.0.1:1/v1/responses');
    await redirected.text();

    const refused = await fetch(`${url}/responses`, { method: 'POST', body });
    assert.equal(refused.status, 401);
    assert.equal(refused.headers.has('x-synthetic-echo'), false);
    await refused.text();
    assert.deepEqual(
      fake.state.requests.map((request) => [request.method, request.authOk, request.body]),
      [
        ['POST', true, body],
        ['POST', false, body],
      ],
    );
  } finally {
    await fake.close();
  }
});

test('scenario markers in the request select a controlled fault', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const httpError = await post(fake.port, ask('please durio-fake:http-error'));
    assert.equal(httpError.status, 500);
    assert.match(httpError.text, /synthetic upstream failure/);

    const noUsage = sseEvents((await post(fake.port, ask('durio-fake:no-usage'))).text);
    assert.equal(noUsage.at(-1).type, 'response.completed');
    assert.equal('usage' in noUsage.at(-1).response, false);
    assert.equal(
      noUsage.some((e) => e.response?.usage),
      false,
      'no event carries usage',
    );

    const cut = await post(fake.port, ask('durio-fake:stream-cut'));
    assert.match(cut.text, /response\.output_text\.delta/);
    assert.doesNotMatch(cut.text, /response\.completed/);

    const echo = await post(fake.port, ask('durio-fake:echo-key'));
    assert.equal(echo.status, 400);
    assert.ok(echo.text.includes(KEY), 'the error body echoes the credential it received');

    assert.deepEqual(
      fake.state.requests.map((r) => r.scenario),
      ['http-error', 'no-usage', 'stream-cut', 'echo-key'],
    );
  } finally {
    await fake.close();
  }
});

test('the observation endpoint returns captured requests without capturing itself', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    await post(fake.port, ask('hello'));
    const observed = await (await fetch(`http://127.0.0.1:${fake.port}/__fake/requests`)).json();
    assert.deepEqual(observed, fake.state.requests);
    assert.equal(fake.state.requests.length, 1);
  } finally {
    await fake.close();
  }
});

test('a non-streaming request gets the whole JSON response, and unknown routes are 404', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const whole = await post(fake.port, { model: 'fake', input: 'hi' });
    assert.equal(whole.status, 200);
    assert.deepEqual(JSON.parse(whole.text).usage, fake.usage);
    const missing = await fetch(`http://127.0.0.1:${fake.port}/v1/models`, {
      headers: { authorization: `Bearer ${KEY}` },
    });
    assert.equal(missing.status, 404);
  } finally {
    await fake.close();
  }
});

test('only POST /responses is answered, and a body that is not JSON gets the whole response', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const get = await fetch(`http://127.0.0.1:${fake.port}/v1/responses`, {
      headers: { authorization: `Bearer ${KEY}` },
    });
    assert.equal(get.status, 404);
    const raw = await fetch(`http://127.0.0.1:${fake.port}/v1/responses`, {
      method: 'POST',
      headers: { authorization: `Bearer ${KEY}` },
      body: 'not json "stream":true',
    });
    assert.equal(raw.headers.get('content-type'), 'application/json');
  } finally {
    await fake.close();
  }
});

test('the default stream is a fixed, well-formed Responses event sequence', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const events = sseEvents((await post(fake.port, ask('hello'))).text);
    const message = {
      type: 'message',
      id: 'msg_synthetic_1',
      status: 'completed',
      role: 'assistant',
      content: [{ type: 'output_text', text: 'SYNTHETIC_MODEL_REPLY', annotations: [] }],
    };
    const base = { id: 'resp_synthetic', object: 'response', created_at: 0 };
    assert.deepEqual(events, [
      { type: 'response.created', response: { ...base, status: 'in_progress', output: [] } },
      {
        type: 'response.in_progress',
        response: {
          ...base,
          status: 'in_progress',
          output: [],
          usage: { input_tokens: 5, output_tokens: 1, total_tokens: 6 },
        },
      },
      {
        type: 'response.output_item.added',
        output_index: 0,
        item: { ...message, status: 'in_progress', content: [] },
      },
      {
        type: 'response.output_text.delta',
        item_id: 'msg_synthetic_1',
        output_index: 0,
        content_index: 0,
        delta: 'SYNTHETIC_MODEL_REPLY',
      },
      { type: 'response.output_item.done', output_index: 0, item: message },
      {
        type: 'response.completed',
        response: { ...base, status: 'completed', output: [message], usage: fake.usage },
      },
    ]);
  } finally {
    await fake.close();
  }
});

test('echo scenarios put the received credential in a header, an event name and across transport chunks', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const echo = await post(fake.port, ask('durio-fake:echo-key'));
    assert.equal(echo.headers.get('x-synthetic-echo'), `Bearer ${KEY}`);

    const stream = await post(fake.port, ask('durio-fake:echo-key-stream'));
    assert.equal(stream.status, 200);
    assert.equal(stream.headers.get('x-synthetic-echo'), `Bearer ${KEY}`);
    assert.equal(stream.headers.get(`x-key-${KEY}`), '1');
    assert.equal(stream.headers.get('content-type'), 'Text/Event-Stream; charset=utf-8');
    assert.match(stream.text, new RegExp(`event: synthetic\\.echo Bearer ${KEY}\n`));
    assert.ok(
      stream.chunks.some((c) => c.endsWith(KEY.slice(0, 8))),
      `the credential is split across chunks: ${JSON.stringify(stream.chunks)}`,
    );
    assert.match(
      stream.text,
      /\n\nevent: response\.output_text\.delta\n/,
      'the split frame starts on a frame boundary',
    );
    const reply = {
      type: 'message',
      id: 'msg_synthetic_1',
      status: 'completed',
      role: 'assistant',
      content: [{ type: 'output_text', text: `echo Bearer ${KEY}`, annotations: [] }],
    };
    const base = { id: 'resp_synthetic', object: 'response', created_at: 0 };
    assert.deepEqual(sseEvents(stream.text), [
      { type: 'response.created', response: { ...base, status: 'in_progress', output: [] } },
      { type: 'synthetic.echo' },
      { type: 'response.output_item.added', output_index: 0, item: { ...reply, status: 'in_progress', content: [] } },
      {
        type: 'response.output_text.delta',
        item_id: 'msg_synthetic_1',
        output_index: 0,
        content_index: 0,
        delta: `echo Bearer ${KEY}`,
      },
      { type: 'response.output_item.done', output_index: 0, item: reply },
      {
        type: 'response.completed',
        response: { ...base, status: 'completed', output: [reply], usage: fake.usage },
      },
    ]);
  } finally {
    await fake.close();
  }
});

test('stream endings without a terminal event: an empty stream and a half frame both end normally', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const empty = await post(fake.port, ask('durio-fake:sse-empty'));
    assert.equal(empty.status, 200);
    assert.equal(empty.headers.get('content-type'), 'text/event-stream');
    assert.equal(empty.text, ': keep-alive\n\n', 'only a comment, then a normal end');

    const half = await post(fake.port, ask('durio-fake:sse-half'));
    assert.equal(half.status, 200);
    assert.doesNotMatch(half.text, /READ_ERROR/, 'the connection ends normally');
    assert.match(half.text, /response\.output_text\.delta/);
    assert.doesNotMatch(half.text, /response\.completed/);
    assert.ok(half.text.endsWith('"delta":"TRUNC'), 'the last frame is cut in half');
  } finally {
    await fake.close();
  }
});

test('a query string does not change the route', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const reply = await post(fake.port, ask('hello'), KEY, '/v1/responses?probe=1');
    assert.equal(reply.status, 200);
    assert.equal(fake.state.requests[0].url, '/v1/responses?probe=1');
  } finally {
    await fake.close();
  }
});

// 票 45：shell 工具往返。首轮提出工具调用；后续请求必须带回同一 call_id 的正确工具结果才给最终回复。
const toolTurn = (scenario, output, callId = `call_synthetic_${scenario}`) => ({
  model: 'fake',
  stream: true,
  input: [
    { role: 'user', content: `durio-fake:${scenario}` },
    { type: 'function_call', id: 'fc_synthetic_1', call_id: callId, name: 'bash', arguments: '{}' },
    { type: 'function_call_output', call_id: callId, output },
  ],
});

test('a shell scenario first proposes one bash call whose arguments and call id are in the stream', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const { status, text } = await post(fake.port, ask('please durio-fake:shell-ok'));
    assert.equal(status, 200);
    const events = sseEvents(text);
    assert.deepEqual(
      events.map((e) => e.type),
      [
        'response.created',
        'response.output_item.added',
        'response.function_call_arguments.delta',
        'response.function_call_arguments.done',
        'response.output_item.done',
        'response.completed',
      ],
    );
    const call = events.at(-1).response.output[0];
    assert.equal(call.type, 'function_call');
    assert.equal(call.call_id, 'call_synthetic_shell-ok');
    assert.equal(call.name, 'bash');
    assert.match(JSON.parse(call.arguments).command, /cat durio-marker\.txt/);
    assert.deepEqual(events[4].item, call);
    // Pi 按 output_index 与 item_id 把各事件归到同一个工具调用。
    assert.deepEqual(
      events.slice(1, 5).map((e) => [e.output_index, e.item_id ?? e.item.id]),
      Array(4).fill([0, 'fc_synthetic_1']),
    );
    assert.equal(events[2].delta, call.arguments);
    assert.equal(events[3].arguments, call.arguments);
    assert.deepEqual(events[1].item, { ...call, arguments: '', status: 'in_progress' });
    assert.deepEqual(events.at(-1).response.usage, fake.usage);
  } finally {
    await fake.close();
  }
});

test('the final reply comes only after the matching call id carries the expected tool result', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const good = await post(fake.port, toolTurn('shell-ok', 'DURIO_WORKSPACE_MARKER\n/tmp/ws'));
    assert.equal(good.status, 200);
    const reply = sseEvents(good.text).find((e) => e.type === 'response.output_text.delta');
    assert.equal(reply.delta, 'SYNTHETIC_TOOL_REPLY');

    const wrongId = await post(fake.port, toolTurn('shell-ok', 'DURIO_WORKSPACE_MARKER', 'call_other'));
    const wrongOutput = await post(fake.port, toolTurn('shell-ok', 'nothing useful'));
    for (const refused of [wrongId, wrongOutput]) {
      assert.equal(refused.status, 400);
      assert.match(refused.text, /tool result/);
    }
    assert.deepEqual(
      fake.state.requests.map((r) => r.toolResult?.callId ?? null),
      ['call_synthetic_shell-ok', 'call_other', 'call_synthetic_shell-ok'],
      'every follow-up records the call id it carried',
    );
  } finally {
    await fake.close();
  }
});

test('the failing and long-output scenarios each accept only their own kind of result', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const failed = await post(fake.port, toolTurn('shell-fail', 'SYNTHETIC_STDERR\n\nCommand exited with code 3'));
    const failedAsSuccess = await post(fake.port, toolTurn('shell-fail', 'SYNTHETIC_STDERR'));
    const long = await post(fake.port, toolTurn('shell-long', '2999\n3000\n\n[Showing lines 1001-3000 of 3000.]'));
    const longUntruncated = await post(fake.port, toolTurn('shell-long', '3000'));
    const slow = await post(fake.port, toolTurn('shell-slow', 'anything'));
    const gated = await post(fake.port, toolTurn('shell-gated', 'SYNTHETIC_EXITED'));
    const probe = await post(fake.port, toolTurn('shell-probe', 'denied\nDURIO_PROBE_DONE'));
    const probeCut = await post(fake.port, toolTurn('shell-probe', 'denied'));

    const delta = (r) => sseEvents(r.text).find((e) => e.type === 'response.output_text.delta').delta;
    assert.equal(delta(failed), 'SYNTHETIC_TOOL_FAILURE_SEEN');
    assert.equal(delta(long), 'SYNTHETIC_LONG_OUTPUT_SEEN');
    assert.equal(delta(probe), 'SYNTHETIC_PROBE_SEEN');
    assert.deepEqual(
      [failedAsSuccess.status, longUntruncated.status, slow.status, gated.status, probeCut.status],
      [400, 400, 400, 400, 400],
      'a result that is not the expected one never gets the final reply',
    );
  } finally {
    await fake.close();
  }
});

// 票 58：`held` 的场景在第一个事件之后停住，`/__fake/release` 放行此刻所有停住的响应流，之后照常提出调用。
test('a held scenario stops its stream after the first event until it is released', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const reply = post(fake.port, ask('durio-fake:model-held'));
    let settled = false;
    void reply.then(() => (settled = true));
    while (fake.state.requests.length === 0) await new Promise((r) => setTimeout(r, 10));
    await new Promise((r) => setTimeout(r, 200));
    assert.equal(settled, false, 'the stream is still open before the release');

    const release = await fetch(`http://127.0.0.1:${fake.port}/__fake/release`, { method: 'POST' });
    assert.deepEqual(await release.json(), { released: 1 });
    const { status, text } = await reply;
    assert.equal(status, 200);
    const call = sseEvents(text).at(-1).response.output[0];
    assert.equal(call.call_id, 'call_synthetic_model-held');
    assert.match(JSON.parse(call.arguments).command, /durio-ran\.log/);
    assert.equal(fake.state.requests.length, 1, 'the release itself is not a captured request');
  } finally {
    await fake.close();
  }
});

test('the pause scenario accepts only the result of the command that wrote its file', async () => {
  const fake = await startFakeModel({ upstreamKey: KEY });
  try {
    const done = await post(fake.port, toolTurn('pause-gated', 'SYNTHETIC_PAUSE_GATED_DONE\n'));
    const cut = await post(fake.port, toolTurn('pause-gated', 'aborted'));
    const delta = sseEvents(done.text).find((e) => e.type === 'response.output_text.delta').delta;
    assert.equal(delta, 'SYNTHETIC_PAUSE_RESUMED');
    assert.equal(cut.status, 400);
  } finally {
    await fake.close();
  }
});
