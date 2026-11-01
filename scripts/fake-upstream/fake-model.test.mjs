import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { startFakeModel } from './fake-model.mjs';

const KEY = 'synthetic-upstream-key';

async function post(port, body, key = KEY) {
  const response = await fetch(`http://127.0.0.1:${port}/v1/responses`, {
    method: 'POST',
    headers: { authorization: `Bearer ${key}`, 'content-type': 'application/json' },
    body: JSON.stringify(body),
  });
  // 逐块读取：断流时保留断开前已收到的内容。
  let text = '';
  const decoder = new TextDecoder();
  try {
    for await (const chunk of response.body) text += decoder.decode(chunk, { stream: true });
  } catch (e) {
    text += `\nREAD_ERROR ${e.cause?.code ?? e}`;
  }
  return { status: response.status, text };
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
