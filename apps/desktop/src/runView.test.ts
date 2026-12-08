import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  ApprovalView,
  AttemptRecords,
  AttemptView,
  BaselineView,
  ChangeBatchView,
  ProviderBinding,
  QueuedRunView,
  ReportedUsage,
  RunDetail,
  RunReadiness,
  RunSummary,
  StopAnswer,
  ToolCallView,
  WorkspaceView,
} from '@durio/protocol';
import {
  acceptanceOutcome,
  attemptLabel,
  bindingFacts,
  canSend,
  classifyToolCategory,
  composerTarget,
  credentialVersionLine,
  describeChangeBatch,
  earliestRestorableLine,
  describeRun,
  describeToolCall,
  followUpStateMeta,
  formatDurationMs,
  latestOnly,
  parseToolOutputLines,
  prettyBody,
  isolationLine,
  projectChatToolStep,
  queueItemStatusLine,
  readinessLine,
  recordsText,
  requestSources,
  runOutput,
  runRow,
  stopAnswerLine,
  stopView,
  submission,
  summarizeToolTarget,
  toolRecordsText,
  traceFor,
  traceState,
  turnSubmission,
  usageRows,
} from './runView.ts';

const run = (over: Partial<RunSummary> = {}): RunSummary => ({
  id: 'r1',
  taskId: 't1',
  sessionId: 's1',
  turnId: 'u1',
  turnSeq: 1,
  projectId: 'p1',
  workspaceId: 'w1',
  workspaceRoot: '/ws',
  workspaceLabel: 'ws',
  workspaceRemoved: false,
  input: 'hi',
  status: { state: 'completed' },
  output: 'reply',
  traceGap: null,
  acceptedAt: 1,
  endedAt: 2,
  modelRequestCount: 1,
  stopRequest: null,
  unsettledProcesses: 0,
  reconciledAt: null,
  lastAttemptUnreachable: false,
  contentClearedAt: null,
  followupCount: 0,
  pendingFollowupCount: 0,
  pause: null,
  ...over,
});

const reportedUsage = (over: Partial<ReportedUsage>): ReportedUsage => ({
  raw: '{}',
  source: 'response.completed',
  inputTokens: null,
  cachedInputTokens: null,
  outputTokens: null,
  reasoningTokens: null,
  totalTokens: null,
  ...over,
});

const attempt = (over: Partial<AttemptView> = {}): AttemptView => ({
  id: 'a1',
  attemptNo: 1,
  method: 'POST',
  path: '/responses',
  state: 'completed',
  recordedAt: 1,
  sentAt: 1,
  credentialVersion: null,
  priceBookRevision: null,
  httpStatus: 200,
  endedAt: 2,
  usage: { finalReport: null, snapshot: null, late: null },
  error: null,
  hasResponseRecord: true,
  ...over,
});

test('Trace presents the credential observation of the individual Attempt and reports older gaps', () => {
  assert.equal(
    credentialVersionLine(attempt({ credentialVersion: 'observed-a' }).credentialVersion),
    '凭证观察版本 · observed-a',
  );
  assert.equal(credentialVersionLine(attempt().credentialVersion), '凭证观察版本 · 未记录');
});

test('run status names the stage and detail that the host recorded', () => {
  assert.equal(describeRun({ state: 'accepted' }).label, '已接受');
  assert.equal(describeRun({ state: 'running' }).tone, 'active');
  assert.deepEqual(describeRun({ state: 'completed' }), { tone: 'ok', label: '已完成', detail: '' });
  assert.deepEqual(describeRun({ state: 'failed', stage: 'model', detail: 'HTTP 500' }), {
    tone: 'err',
    label: '失败 · 模型调用',
    detail: 'HTTP 500',
  });
  assert.equal(describeRun({ state: 'failed', stage: 'gateway', detail: 'x' }).label, '失败 · Gateway 断开');
  assert.equal(describeRun({ state: 'aborted', detail: 'stop' }).label, '已中止');
});

test('usage shows missing fields as not returned, never as zero', () => {
  const missing = usageRows({ finalReport: null, snapshot: null, late: null });
  assert.equal(missing.source, '服务商未返回 usage');
  assert.ok(missing.rows.every(([, value]) => value === '未返回'));

  const reported = usageRows({
    finalReport: reportedUsage({ inputTokens: 5, outputTokens: 0 }),
    snapshot: null,
    late: null,
  });
  assert.equal(reported.source, '最终 usage · 来源：response.completed');
  assert.equal(
    usageRows({ finalReport: reportedUsage({ source: 'response body' }), snapshot: null, late: null }).source,
    '最终 usage · 来源：response body',
  );
  assert.deepEqual(reported.rows.slice(0, 3), [
    ['输入', '5'],
    ['其中缓存', '未返回'],
    ['输出', '0'],
  ]);
});

test('an interrupted attempt shows its partial usage and says the final usage is unknown', () => {
  const partial = usageRows({
    finalReport: null,
    snapshot: reportedUsage({ source: 'response.in_progress', inputTokens: 5, outputTokens: 1, totalTokens: 6 }),
    late: null,
  });
  assert.equal(partial.source, '最终用量未知 · 已知部分值来自累计快照 response.in_progress');
  assert.deepEqual(partial.rows, [
    ['输入', '5（部分）'],
    ['其中缓存', '未返回'],
    ['输出', '1（部分）'],
    ['其中推理', '未返回'],
    ['合计', '6（部分）'],
  ]);
});

test('the final report wins field by field; a field it leaves out keeps the partial value, marked as such', () => {
  const merged = usageRows({
    finalReport: reportedUsage({ outputTokens: 3, totalTokens: 8, cachedInputTokens: 0 }),
    snapshot: reportedUsage({ source: 'response.in_progress', inputTokens: 5, outputTokens: 1, totalTokens: 6 }),
    late: null,
  });
  assert.equal(merged.source, '最终 usage · 来源：response.completed');
  assert.deepEqual(merged.rows, [
    ['输入', '5（部分）'],
    ['其中缓存', '0'],
    ['输出', '3'],
    ['其中推理', '未返回'],
    ['合计', '8'],
  ]);
});

test('票 71: late reports are listed apart as not adopted and change none of the values', () => {
  const finalReport = reportedUsage({ outputTokens: 3, totalTokens: 8 });
  const late = reportedUsage({
    source: 'response.in_progress',
    raw: '[{"source":"response.completed","usage":{"output_tokens":4}}]',
    outputTokens: 6,
  });
  const shown = usageRows({ finalReport, snapshot: null, late });
  assert.deepEqual(shown.rows, usageRows({ finalReport, snapshot: null, late: null }).rows);
  assert.equal(
    shown.late,
    '迟到报告（未采用：不改写上面的值，不计入汇总）· 最后一次来自 response.in_progress · 原值 [{"source":"response.completed","usage":{"output_tokens":4}}]',
  );
  assert.equal(usageRows({ finalReport, snapshot: null, late: null }).late, null);
});

test('票 71: a model call left in flight by the last run reads as unrecorded, never as still recording', () => {
  const left = attempt({ state: 'unrecorded', httpStatus: null, endedAt: null, hasResponseRecord: false });
  assert.equal(attemptLabel(left), '未记录：宿主退出时仍在进行，结束事实、响应与 usage 均未知');
  // 原生观察发现：usage 不是「服务商未返回」，而是没有记录下来。
  const usage = usageRows(left.usage, left.state);
  assert.equal(usage.source, 'usage 未记录：宿主退出时这次调用仍在进行，不知道服务商是否返回');
  assert.ok(usage.rows.every(([, value]) => value === '未知'));
  assert.equal(
    traceState(run({ status: { state: 'failed', stage: 'gateway', detail: 'x' } }), [left]),
    '记录缺口：有模型调用在宿主退出时仍在进行，结束事实未记录',
  );
});

test('trace state reports gaps and unfinished records instead of claiming completeness', () => {
  assert.match(traceState(run({ traceGap: '请求记录保存失败' }), []), /^记录缺口：请求记录保存失败/);
  assert.equal(traceState(run({ status: { state: 'running' } }), [attempt({ state: 'inFlight' })]), '记录中');
  assert.equal(traceState(run(), [attempt()]), '已记录 1 次模型调用');
  assert.equal(traceState(run({ modelRequestCount: 0 }), []), '没有模型调用记录');
});

test('attempt labels carry the HTTP status and failure', () => {
  assert.equal(attemptLabel(attempt()), '完成 · HTTP 200');
  assert.equal(attemptLabel(attempt({ state: 'httpError', httpStatus: 500 })), 'HTTP 错误 · HTTP 500');
  assert.equal(attemptLabel(attempt({ state: 'streamInterrupted' })), '响应流中断 · HTTP 200');
  assert.equal(attemptLabel(attempt({ state: 'upstreamUnreachable', httpStatus: null })), '无法连接上游');
  assert.equal(attemptLabel(attempt({ state: 'upstreamFailed' })), '上游以失败或未完成结束 · HTTP 200');
});

test('output: live text while running, the stored output once the run has ended', () => {
  assert.equal(runOutput(run({ status: { state: 'running' }, output: null }), 'partial'), 'partial');
  assert.equal(runOutput(run({ output: 'stored' }), 'stale live text'), 'stored');
  assert.equal(runOutput(run({ status: { state: 'failed', stage: 'model', detail: 'x' }, output: null }), 'x'), '');
});

test('a reopened view shows the output the host recorded so far until live text arrives', () => {
  const running = run({ status: { state: 'running' }, output: 'recorded so far' });
  assert.equal(runOutput(running, undefined), 'recorded so far', 'nothing streamed since the view reopened');
  assert.equal(runOutput(running, 'recorded so far and more'), 'recorded so far and more');
  assert.equal(runOutput(run({ status: { state: 'accepted' }, output: null }), undefined), '');
});

test('a submission keeps its idempotency key until the host has received it, and changed content gets a new one', () => {
  let minted = 0;
  const mint = () => `k${++minted}`;
  const content = { input: 'build it', taskId: null, attachments: [] };
  const first = submission(undefined, content, mint);
  assert.deepEqual(first, { content, key: 'k1' });
  assert.equal(
    submission(first, { input: 'build it', taskId: null, attachments: [] }, mint),
    first,
    'a retry without a reply reuses the key',
  );
  assert.equal(submission(first, { ...content, input: 'build it again' }, mint).key, 'k2');
  assert.equal(submission(first, { ...content, taskId: 't1' }, mint).key, 'k3', 'continuing a task is another input');
  assert.equal(
    submission(first, { ...content, attachments: [{ kind: 'file', path: 'a.md' }] }, mint).key,
    'k4',
    'other attachments are another input',
  );
  // 票 148：切换目标工作目录后即使输入、续作 Task 与附件完全相同，也必须铸造新的幂等键。
  const wsA = submission(undefined, { workspaceId: 'wA', ...content }, mint);
  assert.equal(wsA.key, 'k5');
  assert.equal(submission(wsA, { workspaceId: 'wA', ...content }, mint), wsA, 'same workspace retries reuse key');
  const wsB = submission(wsA, { workspaceId: 'wB', ...content }, mint);
  assert.equal(wsB.key, 'k6', 'switching target Workspace must mint a fresh idempotency key');
  assert.deepEqual(turnSubmission('wB', wsB, undefined), {
    workspaceId: 'wB',
    input: 'build it',
    taskId: null,
    attachments: [],
    gateDecision: null,
    idempotencyKey: 'k6',
  });
});

test('a submission to the host carries its content, key and the gate decision that let it through', () => {
  const content = { input: 'go', taskId: 't1', attachments: [{ kind: 'file' as const, path: 'a.md' }] };
  assert.deepEqual(turnSubmission('w1', { content, key: 'k1' }, 'd1'), {
    workspaceId: 'w1',
    ...content,
    gateDecision: 'd1',
    idempotencyKey: 'k1',
  });
  assert.equal(turnSubmission('w1', { content, key: 'k1' }, undefined).gateDecision, null);
});

test('the host’s reply to a submission: the received run, the original run of a repeat, or a conflict', () => {
  const accepted = run({ id: 'r9', status: { state: 'accepted' } });
  const received = { runId: 'r9', taskId: 't1' };
  assert.deepEqual(acceptanceOutcome({ kind: 'accepted', run: accepted, replayed: false }), received);
  assert.deepEqual(acceptanceOutcome({ kind: 'accepted', run: accepted, replayed: true }), received);
  const conflict = acceptanceOutcome({ kind: 'conflict', runId: 'r7' });
  assert.equal(conflict.runId, undefined, 'nothing new was received');
  assert.match(conflict.error ?? '', /r7/);
  const erased = acceptanceOutcome({ kind: 'erased', runId: 'r5' });
  assert.equal(erased.runId, undefined, '票 130: nothing is dispatched again');
  assert.equal(erased.error, '这次提交的幂等键对应的原 Run r5 已彻底清除，未再执行');

  const queuedItem: QueuedRunView = {
    id: 'q1',
    projectId: 'p1',
    workspaceId: 'w1',
    workspaceRoot: '/ws',
    workspaceLabel: 'ws',
    sessionId: 's1',
    taskId: 't9',
    turnId: 'turn-q',
    input: 'queued task',
    position: 1,
    state: 'queued',
    waitReason: '已达并发上限（当前 2/2）',
    runId: null,
    needsUserConfirm: false,
    createdAt: 100,
    updatedAt: 100,
    cancelledAt: null,
  };
  assert.deepEqual(acceptanceOutcome({ kind: 'queued', queueItem: queuedItem, replayed: false }), {
    queueItem: queuedItem,
    taskId: 't9',
  });
});

test('票 173: followUpStateMeta exposes exact 3-state meta, queueItemStatusLine, and paused slot recycling', () => {
  assert.deepEqual(followUpStateMeta('queued'), { label: '排队中', tone: 'active', canResend: false });
  assert.deepEqual(followUpStateMeta('acceptedWaitingBoundary'), {
    label: '已接受 · 等安全边界再生效',
    tone: 'active',
    canResend: false,
  });
  assert.deepEqual(followUpStateMeta('adopted'), { label: '已加入执行', tone: 'ok', canResend: false });
  assert.equal(followUpStateMeta('unconsumed').canResend, true);
  assert.equal(followUpStateMeta('unsupported').canResend, true);
  assert.equal(followUpStateMeta('cancelled').canResend, false);

  const baseQueue: QueuedRunView = {
    id: 'q1',
    projectId: 'p1',
    workspaceId: 'w1',
    workspaceRoot: '/ws',
    workspaceLabel: 'ws',
    sessionId: null,
    taskId: null,
    turnId: null,
    input: 'hi',
    position: 1,
    state: 'queued',
    waitReason: '同目录已有写入占用',
    runId: null,
    needsUserConfirm: false,
    createdAt: 1,
    updatedAt: 1,
    cancelledAt: null,
  };
  assert.equal(queueItemStatusLine(baseQueue), '同目录已有写入占用');
  assert.match(queueItemStatusLine({ ...baseQueue, waitReason: null, needsUserConfirm: true }), /确认启动/);
  assert.match(queueItemStatusLine({ ...baseQueue, waitReason: null, state: 'reconcileNeeded' }), /核对/);
});

test('request bodies are shown as formatted JSON when they are JSON', () => {
  assert.equal(prettyBody('{"a":1}'), '{\n  "a": 1\n}');
  assert.equal(prettyBody('not json'), 'not json');
});

test('only the latest of overlapping reads is applied', async () => {
  const applied: string[] = [];
  const read = latestOnly<string>();
  let releaseFirst!: (v: string) => void;
  const first = read(
    () => new Promise((r) => (releaseFirst = r)),
    (v) => applied.push(v),
  );
  const second = read(
    () => Promise.resolve('new'),
    (v) => applied.push(v),
  );
  await second;
  releaseFirst('old');
  await first;
  assert.deepEqual(applied, ['new']);
});

const ws: WorkspaceView = {
  workspace: { id: 'w1', projectId: 'p1', rootPath: '/ws', registeredAt: 1 },
  directory: { state: 'available', empty: false },
};
const gone: WorkspaceView = {
  ...ws,
  directory: { state: 'unavailable', problem: { kind: 'missing', detail: 'No such file or directory (os error 2)' } },
};
const ready: RunReadiness = {
  blocked: null,
  isolation: { state: 'passed' },
  modelService: {
    label: 'fake-upstream (test)',
    modelId: 'fake-model',
    protocol: 'openai-responses',
    baseUrl: 'http://127.0.0.1:1/v1',
    credentialSource: '环境变量 K',
  },
};

test('the composer sends only with input, an available current workspace and a host that can dispatch', () => {
  assert.equal(canSend('hi', ready, ws), true);
  assert.equal(canSend('  ', ready, ws), false);
  assert.equal(canSend('hi', undefined, ws), false);
  assert.equal(canSend('hi', { ...ready, blocked: 'Gateway 未连接' }, ws), false);
  assert.equal(canSend('hi', ready, null), false);
  assert.equal(canSend('hi', ready, undefined), false);
  assert.equal(canSend('hi', ready, gone), false);
});

test('the composer sends to the current workspace and says where, or that no folder is open', () => {
  assert.deepEqual(composerTarget(ws), { id: 'w1', line: '/ws' });
  assert.deepEqual(composerTarget(gone), { id: 'w1', line: '/ws' });
  assert.deepEqual(composerTarget(null), { id: undefined, line: '尚未打开文件夹' });
  assert.deepEqual(composerTarget(undefined), { id: undefined, line: '尚未打开文件夹' });
});

// 票 70：Binding 显示受理时选用的来源与交给 Provider 的参数及其来源；旧 Run 没有记录时如实写缺失，不按此刻的设置补。
test('the binding facts show the chosen source and the parameters with where they came from', () => {
  const binding: ProviderBinding = {
    agentProvider: 'pi-sdk',
    sdkPackage: '@earendil-works/pi-coding-agent',
    sdkVersion: '1.4.0',
    adapterVersion: '0.1.0',
    serviceId: 1,
    modelService: 'OpenDesign',
    modelId: 'model-a',
    protocol: 'openai-responses',
    upstreamBaseUrl: 'https://api.example.test/v1',
    relayEndpoint: 'http://127.0.0.1:2/runs/r/v1',
    credentialSource: '登录钥匙串 opendesign（设置修订 3）',
    modelSource: { kind: 'settings', revision: 3 },
    parameters: {
      limits: { contextWindow: 128000, maxOutputTokens: 16384, reasoning: false },
      source: 'adapterDefault',
      rulesVersion: null,
    },
  };
  assert.deepEqual(bindingFacts(binding), [
    ['Provider', 'pi-sdk · @earendil-works/pi-coding-agent 1.4.0 · adapter 0.1.0'],
    ['模型服务', 'OpenDesign · model-a · openai-responses'],
    ['选用来源', '设置修订 3（受理时冻结，之后的修订不影响本 Run）'],
    ['上游', 'https://api.example.test/v1'],
    ['凭证来源', '登录钥匙串 opendesign（设置修订 3）'],
    ['参数', '上下文 128000 · 输出上限 16384 · 推理关闭（adapter 默认值，未经该模型验证；没有参数调整规则）'],
    ['中继端点', 'http://127.0.0.1:2/runs/r/v1'],
    ['服务身份', '服务 #1'],
  ]);
  const env = bindingFacts({ ...binding, modelSource: { kind: 'environment' } });
  assert.equal(env[2]![1], '开发接缝（DURIO_MODEL_* 环境变量）');
  const ruled = bindingFacts({ ...binding, parameters: { ...binding.parameters!, rulesVersion: 4 } });
  assert.match(ruled[5]![1], /参数调整规则版本 4/);
  const old = bindingFacts({
    ...binding,
    serviceId: null,
    credentialSource: null,
    modelSource: null,
    parameters: null,
  });
  assert.deepEqual(old.at(-1), ['服务身份', '未知（不按名称匹配价格）']);
  assert.deepEqual(
    [old[2]![1], old[4]![1], old[5]![1]],
    ['缺失（此 Run 受理时未记录）', '缺失（此 Run 受理时未记录）', '缺失（此 Run 受理时未记录）'],
  );
});

test('the readiness line states why dispatch is blocked, or which model path is used', () => {
  assert.equal(readinessLine(undefined), '正在读取宿主状态…');
  assert.equal(
    readinessLine({ blocked: 'Gateway 未连接', isolation: { state: 'passed' }, modelService: null }),
    '不可派发 Run：Gateway 未连接',
  );
  const line = readinessLine(ready);
  assert.match(line, /^可派发 · Pi SDK 经宿主中继 · fake-upstream \(test\) · fake-model · openai-responses/);
  assert.match(line, /凭证：环境变量 K/);
});

test('the isolation line says what the startup self-check found and what still works after a failure', () => {
  assert.equal(isolationLine(undefined), null);
  assert.deepEqual(isolationLine({ ...ready, isolation: { state: 'pending' } }), {
    tone: 'active',
    text: '隔离自检进行中',
  });
  assert.deepEqual(isolationLine(ready), {
    tone: 'ok',
    text: '隔离自检通过 · 命令只在 Seatbelt 边界内运行：Workspace 可读写，应用数据区、主目录与 loopback 被拒',
  });
  assert.deepEqual(isolationLine({ ...ready, isolation: { state: 'failed', detail: '无法进入执行边界' } }), {
    tone: 'err',
    text: '隔离自检未通过：无法进入执行边界 · 不开始新 Run；浏览、编辑与诊断照常',
  });
});

test('a run row shows status, output and any trace gap', () => {
  const row = runRow(run({ traceGap: 'blob 写入失败' }), undefined, true);
  assert.deepEqual(
    [row.label, row.dot, row.output, row.note, row.selected],
    ['已完成', 'bg-ok', 'reply', 'Trace 记录缺口：blob 写入失败', true],
  );
  assert.equal(runRow(run(), undefined, false).note, '');
  assert.equal(
    runRow(run({ status: { state: 'failed', stage: 'model', detail: 'HTTP 500' } }), '', false).note,
    'HTTP 500',
  );
});

test('a run that failed because the model service could not be reached says so in plain words', () => {
  const relay = 'durio-relay API error (502): {"message":"durio relay: 无法连接上游","type":"durio_relay"}';
  const offline = run({ status: { state: 'failed', stage: 'model', detail: relay }, lastAttemptUnreachable: true });
  const row = runRow(offline, undefined, false);
  assert.equal(row.label, '失败 · 模型调用');
  assert.equal(
    row.note,
    '无法连接模型服务：网络不可用，或服务地址无法访问。请检查网络后重新发送；连接错误原文见 Trace 中各次 Attempt 的记录',
  );
  const answered = run({ status: { state: 'failed', stage: 'model', detail: 'HTTP 500' } });
  assert.equal(runRow(answered, undefined, false).note, 'HTTP 500');
  const gateway = run({
    status: { state: 'failed', stage: 'gateway', detail: 'Gateway 退出' },
    lastAttemptUnreachable: true,
  });
  assert.equal(
    runRow(gateway, undefined, false).note,
    'Gateway 退出',
    'only a model-stage failure is explained this way',
  );
});

test('saved records render as the request payload and ordered response events', () => {
  const records: AttemptRecords = {
    request: { method: 'POST', path: '/responses', headers: [], body: '{"a":1}' },
    response: {
      status: 200,
      headers: [],
      events: [
        { seq: 1, receivedAt: 105, event: 'response.created', data: '{}' },
        { seq: 2, receivedAt: 112, event: null, data: 'x' },
      ],
      body: 'tail',
      transportError: 'reset',
    },
  };
  const text = recordsText(records, attempt({ sentAt: 100 }));
  assert.equal(text.request, '{\n  "a": 1\n}');
  assert.equal(text.response, 'HTTP 200 · 传输错误：reset\n#1 +5ms response.created {}\n#2 +12ms  x\ntail');
  const unsent = recordsText(records, attempt({ sentAt: null }));
  assert.equal(
    unsent.response,
    'HTTP 200 · 传输错误：reset · 发送时间未记录，以下为接收时刻（UTC 毫秒）\n#1 @105 response.created {}\n#2 @112  x\ntail',
  );
});

test('票 71: a record whose content is gone, one still to come and one never saved read apart', () => {
  const none = { request: null, response: null };
  assert.deepEqual(recordsText(none, attempt()), {
    request: '请求记录的内容缺失：Blob 库中已没有这份记录',
    response: '响应记录的内容缺失：Blob 库中已没有这份记录',
  });
  assert.equal(
    recordsText(none, attempt({ state: 'inFlight', hasResponseRecord: false, endedAt: null })).response,
    '响应尚未结束：结束后才保存响应记录',
  );
  assert.equal(
    recordsText(none, attempt({ state: 'completed', hasResponseRecord: false })).response,
    '采集缺口：这次响应的记录没有保存',
  );
});

test('trace details are shown only for the selected run', () => {
  const detail = { run: run({ id: 'r1' }), binding: {}, modelRequests: [] } as unknown as RunDetail;
  assert.equal(traceFor(detail, 'r1'), detail);
  assert.equal(traceFor(detail, 'r2'), undefined);
  assert.equal(traceFor(null, 'r1'), undefined);
  assert.equal(traceFor(undefined, undefined), undefined);
});

// ---- 票 45：ToolCall ----

const tool = (over: Partial<ToolCallView> = {}): ToolCallView => ({
  id: 't1',
  seq: 1,
  providerCallId: 'call_1|fc_1',
  modelCallId: 'call_1',
  tool: 'bash',
  command: 'echo hi',
  workspaceRoot: '/ws',
  executor: 'executionSupervisor',
  supervisorPid: 4242,
  grant: {
    readWrite: ['/ws', '/exec/home', '/exec/tmp/r1'],
    readOnly: ['/opt/homebrew'],
    home: '/Users/u',
    denied: ['/Users/u/Library/Application Support/durio', '/Users/u/Library/Keychains'],
    machServices: ['com.apple.trustd.agent'],
    listen: [],
  },
  access: [],
  proposedBy: 'q1',
  resultRequestId: 'q2',
  state: { state: 'exited', exitCode: 0, signal: null },
  stopRequested: false,
  hostStop: null,
  processLeader: 4300,
  collection: { state: 'collected', forced: false },
  requestedAt: 1,
  endedAt: 2,
  outputBytes: 3,
  ...over,
});
const requests = [
  { id: 'q1', seq: 1, attempts: [], sourceToolCallIds: [] },
  { id: 'q2', seq: 2, attempts: [], sourceToolCallIds: ['t1'] },
];

test('Git effects in the timeline describe an observation window and its limits', () => {
  const shown = describeToolCall(
    tool({
      gitEffects: {
        state: 'changed',
        attributionUncertain: true,
        startedAt: 1,
        endedAt: 2,
        effects: [
          { kind: 'newCommit', sha: 'abcd1234ffff' },
          { kind: 'branchSwitched', from: { kind: 'branch', name: 'main' }, to: { kind: 'branch', name: 'feature' } },
          { kind: 'branchCreated', name: 'feature', sha: 'abcd1234ffff' },
          { kind: 'historyRewritten', branch: 'feature', before: '11111111aaaa', after: 'abcd1234ffff' },
        ],
      },
    }),
    requests,
  );
  const facts = Object.fromEntries(shown.facts);
  assert.equal(
    facts['Git 效果'],
    '发生在该 ToolCall 期间：新提交 abcd1234ffff；HEAD／分支变化 main → feature；新建分支 feature @ abcd1234ffff；改写历史 feature：11111111aaaa → abcd1234ffff',
  );
  assert.equal(facts['Git 效果归属'], '归属不确定');
  assert.equal(facts['Git 观察范围'], '不跟踪 index、stash、远端引用与仓库配置');
  const known = describeToolCall(
    tool({
      gitEffects: {
        state: 'changed',
        effects: [{ kind: 'newCommit', sha: 'abcd1234ffff' }],
        attributionUncertain: false,
        startedAt: 1,
        endedAt: 2,
      },
    }),
    requests,
  );
  assert.equal(
    known.facts.some(([label]) => label === 'Git 效果归属'),
    false,
  );
  assert.equal(
    describeToolCall(tool(), requests).facts.some(([label]) => label.startsWith('Git ')),
    false,
  );
});

test('Git effects distinguish unchanged and uncollected facts in the timeline', () => {
  const unchanged = describeToolCall(tool({ gitEffects: { state: 'unchanged', startedAt: 1, endedAt: 2 } }), requests);
  const failed = describeToolCall(tool({ gitEffects: { state: 'notCollected', detail: 'HEAD 无法读取' } }), requests);
  assert.equal(Object.fromEntries(unchanged.facts)['Git 效果'], '该 ToolCall 期间未观察到 Git 变化');
  assert.equal(Object.fromEntries(failed.facts)['Git 效果'], 'Git 效果未采集：HEAD 无法读取');
  assert.equal(Object.fromEntries(failed.facts)['Git 观察范围'], '不跟踪 index、stash、远端引用与仓库配置');
});

test('Git effects name deleted branches and operation boundaries without claiming an author', () => {
  const shown = describeToolCall(
    tool({
      gitEffects: {
        state: 'changed',
        attributionUncertain: false,
        startedAt: 1,
        endedAt: 2,
        effects: [
          { kind: 'branchDeleted', name: 'old', sha: '11111111' },
          { kind: 'branchAdvanced', branch: 'main', before: '11111111', after: '22222222' },
          { kind: 'branchSwitched', from: { kind: 'detached', sha: '11111111' }, to: { kind: 'branch', name: 'main' } },
          {
            kind: 'branchSwitched',
            from: { kind: 'detached', sha: '11111111' },
            to: { kind: 'detached', sha: '22222222' },
          },
          { kind: 'operationStarted', operation: 'merge' },
          { kind: 'operationEnded', operation: 'merge' },
          { kind: 'operationStarted', operation: 'rebase' },
          { kind: 'operationEnded', operation: 'rebase' },
          { kind: 'operationStarted', operation: 'cherryPick' },
          { kind: 'operationEnded', operation: 'revert' },
        ],
      },
    }),
    requests,
  );
  assert.equal(
    Object.fromEntries(shown.facts)['Git 效果'],
    '发生在该 ToolCall 期间：删除分支 old @ 11111111；分支前移 main：11111111 → 22222222；HEAD／分支变化 游离 HEAD @11111111 → main；HEAD／分支变化 游离 HEAD @11111111 → 游离 HEAD @22222222；开始 merge；结束 merge；开始 rebase；结束 rebase；开始 cherry-pick；结束 revert',
  );
});

test('a user-confirmed release keeps the unknown command result and does not claim its Workspace write hold remains', () => {
  const shown = describeToolCall(
    tool({
      state: { state: 'unknown', detail: '原结局未知' },
      collection: { state: 'pending', running: [], detail: '身份不明' },
      userRelease: { confirmedAt: 20, note: '人工已确认停止', applies: true },
    }),
    requests,
  );
  assert.match(shown.label, /结果未知/);
  assert.match(shown.facts.at(-1)?.[1] ?? '', /用户确认、未经核对/);
  assert.match(shown.facts.at(-1)?.[1] ?? '', /此对象的 Workspace 写入占用已解除/);
  assert.doesNotMatch(shown.facts.at(-1)?.[1] ?? '', /占用保持|已核对收束/);
  const stale = describeToolCall(
    tool({
      collection: { state: 'pending', running: [], detail: '身份不明' },
      userRelease: { confirmedAt: 20, note: '旧说明', applies: false },
    }),
    requests,
  );
  assert.match(stale.facts.at(-1)?.[1] ?? '', /Workspace 写入占用保持/);
});

test('a tool call shows its command, executor, workspace and the requests it came from and went to', () => {
  const shown = describeToolCall(tool(), requests);
  assert.deepEqual(shown, {
    tone: 'ok',
    label: 'ToolCall #1 · bash · 退出码 0',
    detail: '',
    facts: [
      ['命令', 'echo hi'],
      ['Workspace', '/ws'],
      ['实际执行者', 'executionSupervisor（pid 4242）'],
      [
        '执行边界',
        'Seatbelt · 可写 /ws、/exec/home、/exec/tmp/r1 · 只读执行 /opt/homebrew · 禁区 /Users/u/Library/Application Support/durio、/Users/u/Library/Keychains',
      ],
      ['补充授权', '无（只有 Workspace 与登记的工具链）'],
      ['调用标识', 'call_1|fc_1 · 模型协议 call_1'],
      ['来源', '模型调用 #1 的响应'],
      ['结果交给模型', '模型调用 #2'],
      ['完整输出', '3 字节'],
      ['宿主停止', '无'],
      ['进程收束', '已收束 · 组长 pid 4300 的进程组里已没有运行中的成员'],
    ],
  });
});

test('a failed, unknown or unstarted command is never shown as a success', () => {
  const failed = describeToolCall(tool({ state: { state: 'exited', exitCode: 3, signal: null } }), requests);
  assert.deepEqual([failed.tone, failed.label], ['err', 'ToolCall #1 · bash · 命令失败 · 退出码 3']);
  const killed = describeToolCall(tool({ state: { state: 'exited', exitCode: 137, signal: 9 } }), requests);
  assert.deepEqual([killed.tone, killed.label], ['err', 'ToolCall #1 · bash · 命令失败 · 被信号 9 终止（退出码 137）']);
  const unknown = describeToolCall(
    tool({ state: { state: 'unknown', detail: '监督器断开' }, outputBytes: null, resultRequestId: null }),
    requests,
  );
  assert.deepEqual(
    [unknown.tone, unknown.label, unknown.detail],
    ['err', 'ToolCall #1 · bash · 结果未知', '监督器断开'],
  );
  assert.deepEqual(unknown.facts.slice(-4, -2), [
    ['结果交给模型', '尚未交给模型'],
    ['完整输出', '未保存'],
  ]);
  const unstarted = describeToolCall(
    tool({ state: { state: 'notStarted', detail: '执行监督器不可用' }, supervisorPid: null, grant: null }),
    requests,
  );
  assert.deepEqual([unstarted.tone, unstarted.label], ['err', 'ToolCall #1 · bash · 未执行']);
  assert.deepEqual(unstarted.facts[2], ['实际执行者', 'executionSupervisor（未启动）']);
  assert.deepEqual(unstarted.facts[3], ['执行边界', '未交给执行监督器']);
  const widened = describeToolCall(
    tool({ access: [{ path: '/real/outside', action: 'write', source: { kind: 'approval', approvalId: 'ap-1' } }] }),
    requests,
  );
  assert.deepEqual(widened.facts[4], ['补充授权', '读写 /real/outside（本 Run 的批准 ap-1）']);
  assert.equal(describeToolCall(tool({ state: { state: 'running' } }), requests).tone, 'active');
});

test('a stop request is shown next to how the command actually ended, never instead of it', () => {
  const exited = (exitCode: number, signal: number | null) =>
    describeToolCall(tool({ state: { state: 'exited', exitCode, signal }, stopRequested: true }), requests);
  assert.deepEqual([exited(0, null).tone, exited(0, null).label], ['ok', 'ToolCall #1 · bash · 退出码 0 · 已请求停止']);
  assert.equal(exited(5, null).label, 'ToolCall #1 · bash · 命令失败 · 退出码 5 · 已请求停止');
  assert.equal(exited(137, 9).label, 'ToolCall #1 · bash · 命令失败 · 被信号 9 终止（退出码 137） · 已请求停止');
  const unstarted = describeToolCall(
    tool({ state: { state: 'notStarted', detail: 'Provider 已请求停止，命令未执行' }, stopRequested: true }),
    requests,
  );
  assert.equal(unstarted.label, 'ToolCall #1 · bash · 未执行 · 已请求停止');
  assert.equal(describeToolCall(tool(), requests).label, 'ToolCall #1 · bash · 退出码 0');
});

test('票 59: why the host stopped a command and how its process group was collected are shown beside its real end', () => {
  const stopped = describeToolCall(
    tool({
      state: { state: 'exited', exitCode: 143, signal: 15 },
      hostStop: '用户请求停止',
      collection: { state: 'collected', forced: true },
    }),
    requests,
  );
  assert.equal(stopped.label, 'ToolCall #1 · bash · 命令失败 · 被信号 15 终止（退出码 143） · 宿主已要求停止');
  assert.deepEqual(stopped.facts.slice(-2), [
    ['宿主停止', '用户请求停止'],
    ['进程收束', '已收束 · 宽限期满后强制终止过 · 组长 pid 4300 的进程组里已没有运行中的成员'],
  ]);
  const pending = describeToolCall(
    tool({
      state: { state: 'unknown', detail: '监督器断开' },
      collection: { state: 'pending', running: [51, 52], detail: '组长 4300 已不是记录的那个进程，未再发信号' },
    }),
    requests,
  );
  assert.deepEqual(pending.facts.at(-1), [
    '进程收束',
    '未确认：组长 4300 已不是记录的那个进程，未再发信号 · 仍在运行 51、52 · Workspace 写入占用保持',
  ]);
  assert.equal(pending.tone, 'err');
  const unidentified = describeToolCall(
    tool({ processLeader: null, collection: { state: 'pending', running: [], detail: '身份不明' } }),
    requests,
  );
  assert.deepEqual(unidentified.facts.at(-1), ['进程收束', '未确认：身份不明 · Workspace 写入占用保持']);
  assert.equal(unidentified.tone, 'err', 'an exit 0 with an unconfirmed collection is not a clean success');
  const unstarted = describeToolCall(
    tool({ state: { state: 'notStarted', detail: 'x' }, processLeader: null, collection: null }),
    requests,
  );
  assert.deepEqual(unstarted.facts.at(-1), ['进程收束', '—（命令没有启动）']);
});

test('票 59: a live run can be stopped once; stopping, ended-by-stop and unsettled collection read apart', () => {
  const requested = { requestedAt: 5, reason: '用户请求停止' };
  assert.deepEqual(stopView(run({ status: { state: 'running' }, endedAt: null })), { canStop: true, note: '' });
  assert.deepEqual(stopView(run({ status: { state: 'accepted' }, endedAt: null })), { canStop: true, note: '' });
  assert.deepEqual(stopView(run({ status: { state: 'running' }, endedAt: null, stopRequest: requested })), {
    canStop: false,
    note: '正在停止（用户请求停止）：不再派发新动作，正在收束在途工作',
  });
  assert.deepEqual(stopView(run({ status: { state: 'aborted', detail: 'x' }, stopRequest: requested })), {
    canStop: false,
    note: '已按请求停止（用户请求停止）',
  });
  assert.deepEqual(stopView(run({ stopRequest: requested, unsettledProcesses: 2 })), {
    canStop: false,
    note: '停止未决：2 个命令的进程收束未确认，Workspace 写入占用保持',
  });
  assert.equal(
    stopView(run({ unsettledProcesses: 1 })).note,
    '停止未决：1 个命令的进程收束未确认，Workspace 写入占用保持',
    'one unconfirmed collection is enough',
  );
  assert.deepEqual(stopView(run()), { canStop: false, note: '' });
  const row = runRow(run({ status: { state: 'running' }, endedAt: null, stopRequest: requested }), 'x', false);
  assert.equal(row.note, '正在停止（用户请求停止）：不再派发新动作，正在收束在途工作');
  assert.equal(row.canStop, false);

  const answer = (kind: StopAnswer['kind']): StopAnswer => ({ kind, run: run() });
  assert.deepEqual(stopAnswerLine(answer('stopping')), { tone: 'ok', text: '已停止派发，正在收束在途工作' });
  assert.deepEqual(stopAnswerLine(answer('repeated')), { tone: 'ok', text: '此前已请求停止' });
  assert.deepEqual(stopAnswerLine(answer('ended')), { tone: 'ok', text: 'Run 已结束，没有可停止的执行' });
});

test('a model request names the tool calls whose results it first carried', () => {
  assert.equal(requestSources(requests[1]!, [tool()]), '来源 ToolCall #1');
  assert.equal(requestSources(requests[0]!, [tool()]), '');
});

test('the full output and the model view are shown separately, with missing records said as missing', () => {
  assert.deepEqual(
    toolRecordsText(
      { output: 'a\nb\n', modelView: { modelRequestId: 'q2', attemptId: 'a2', output: 'b' } },
      tool(),
      requests,
    ),
    {
      output: 'a\nb\n',
      modelView: 'b',
      modelViewTitle: '模型实际收到的结果 · 模型调用 #2（Attempt a2）请求原文中的工具结果',
    },
  );
  const unsaved = tool({ outputBytes: null, resultRequestId: null });
  assert.deepEqual(toolRecordsText({ output: null, modelView: null }, unsaved, requests), {
    output: '完整输出未保存',
    modelView: '尚未交给模型',
    modelViewTitle: '模型实际收到的结果',
  });
});

test('票 71: a saved output or a delivered result whose record is gone is a missing record, not unsaved or undelivered', () => {
  assert.deepEqual(toolRecordsText({ output: null, modelView: null }, tool(), requests), {
    output: '完整输出的内容缺失：Blob 库中已没有这份记录（登记时 3 字节）',
    modelView: '已交给模型调用 #2，但该请求的记录缺失，取不出模型实际收到的结果',
    modelViewTitle: '模型实际收到的结果',
  });
  // 读到的空输出就是空输出，不是缺失。
  const empty = toolRecordsText(
    { output: '', modelView: { modelRequestId: 'q2', attemptId: 'a2', output: '' } },
    tool(),
    requests,
  );
  assert.deepEqual([empty.output, empty.modelView], ['', '']);
});

// 票 53：Change Batch 的身份、基线版本与保护状态。

const baseline = (over: Partial<BaselineView> = {}): BaselineView => ({
  checkpointId: 'cp-1',
  rootPath: '/ws',
  capturedAt: Date.UTC(2026, 10, 3, 8, 0, 0),
  gitCapture: null,
  files: 3,
  directories: 1,
  symlinks: 0,
  bytes: 120,
  exclusions: [],
  gaps: [],
  ...over,
});

const batch = (over: Partial<ChangeBatchView> = {}): ChangeBatchView => ({
  id: 'b-1',
  seq: 1,
  workspaceId: 'w1',
  state: 'open',
  openedAt: 1,
  endedAt: null,
  baseline: baseline(),
  pinned: false,
  checkpointClearedAt: null,
  ...over,
});

test('a change batch shows its identity, baseline version and what is protected', () => {
  const shown = describeChangeBatch(
    batch({
      baseline: baseline({
        exclusions: [
          { path: '.git', rule: 'gitMetadata' },
          { path: 'node_modules', rule: 'dependencies' },
        ],
      }),
    }),
  );

  assert.deepEqual(shown, {
    tone: 'ok',
    label: 'Change Batch #1 · 基线完整，持有写入归属',
    facts: [
      ['批次', 'b-1'],
      ['基线版本', 'cp-1 · 捕获于 2026-11-03T08:00:00.000Z'],
      ['保护范围', '/ws 下 3 个文件、1 个目录、0 个链接，共 120 字节；不按 ignore 规则排除'],
      ['保护状态', '完整'],
    ],
    excluded: [
      '.git — Git 元数据：不进检查点，代码回退不改动它',
      'node_modules — 依赖安装目录：不保护，恢复时不会还原，需由包管理器重新生成',
    ],
    gaps: [],
    retention: '',
    pin: { pinned: false, label: '固定', available: true },
  });
});

test('an incomplete baseline is shown as blocked with every unprotected path and why', () => {
  const shown = describeChangeBatch(
    batch({
      state: 'blocked',
      endedAt: 2,
      baseline: baseline({
        gaps: [
          { path: '.env', reason: { kind: 'secretContent' } },
          { path: 'big.mov', reason: { kind: 'tooLarge', bytes: 60000000, limit: 50000000 } },
          { path: 'pipe', reason: { kind: 'specialFile', fileType: 'fifo' } },
          { path: 'locked', reason: { kind: 'unreadable', detail: 'Permission denied (os error 13)' } },
          { path: 'src', reason: { kind: 'changedDuringCapture' } },
          { path: 'odd', reason: { kind: 'nonUtf8Name' } },
        ],
      }),
    }),
  );

  assert.equal(shown.tone, 'err');
  assert.equal(shown.label, 'Change Batch #1 · 基线不完整，已阻止写入');
  assert.deepEqual(shown.facts.at(-1), ['保护状态', '不完整：6 项未能保护，未开始写入']);
  assert.deepEqual(shown.gaps, [
    '.env — 含宿主已知的秘密：原样保存会泄露，脱敏后又不是原版本，未保存',
    'big.mov — 超过单文件上限（60000000 / 50000000 字节），未保存',
    'pipe — 不支持的特殊文件（fifo）',
    'locked — 读取失败：Permission denied (os error 13)',
    'src — 捕获期间被改动，无法确认版本',
    'odd — 名称不是 UTF-8，无法准确记录',
  ]);
});

test('a capturing batch has no baseline and an ended batch claims no process collection or lease release', () => {
  const capturing = describeChangeBatch(batch({ state: 'capturing', baseline: null }));
  assert.equal(capturing.tone, 'active');
  assert.equal(capturing.label, 'Change Batch #1 · 正在建立写入前基线');
  assert.deepEqual(capturing.facts.slice(1), [
    ['基线版本', '尚未建立'],
    ['保护范围', '—'],
    ['保护状态', '尚无基线，未开始写入'],
  ]);

  const unfinished = describeChangeBatch(batch({ state: 'released', endedAt: 3, baseline: null }));
  assert.equal(unfinished.tone, 'err');

  const done = describeChangeBatch(batch({ state: 'released', endedAt: 3 }));
  assert.equal(done.tone, 'ok');
  assert.deepEqual(
    [unfinished.label, done.label],
    ['Change Batch #1 · 基线未建立，批次已结束', 'Change Batch #1 · 批次已结束'],
  );
});

test('票 127: a pinned batch offers to unpin and a cleared one says its checkpoint is gone and cannot be pinned', () => {
  assert.deepEqual(describeChangeBatch(batch({ state: 'released', endedAt: 2 })).pin, {
    pinned: false,
    label: '固定',
    available: true,
  });
  assert.deepEqual(describeChangeBatch(batch({ state: 'released', endedAt: 2, pinned: true })).pin, {
    pinned: true,
    label: '取消固定',
    available: true,
  });

  const cleared = describeChangeBatch(batch({ state: 'released', endedAt: 2, checkpointClearedAt: 3 }));
  assert.equal(cleared.retention, '检查点已按保留规则清理：这个批次不能再恢复');
  assert.deepEqual(cleared.facts.slice(1, 3), [
    ['基线版本', 'cp-1 · 基线内容已清理'],
    ['保护范围', '基线内容已清理'],
  ]);
  assert.equal(cleared.pin.available, false);
  assert.equal(describeChangeBatch(batch()).retention, '');
});

test('票 127: the batch area says how far back the Workspace can still be restored', () => {
  assert.equal(earliestRestorableLine(Date.UTC(2026, 10, 3, 8, 0, 0)), '最早可恢复到 2026-11-03T08:00:00.000Z');
  assert.equal(earliestRestorableLine(null), '当前 Workspace 没有可以恢复的检查点');
});

test('票 148: runRow hides Workspace badge in single-root active view and shows label / 已移除 in multi-root or removed runs', () => {
  const activeRun = run({ workspaceId: 'w-a', workspaceRoot: '/repos/repo-a', workspaceLabel: 'repo-a' });
  assert.equal(runRow(activeRun, undefined, false, false).workspaceBadge, undefined);
  assert.deepEqual(runRow(activeRun, undefined, false, true).workspaceBadge, { label: 'repo-a', removed: false });

  const removedRun = run({
    workspaceId: 'w-gone',
    workspaceRoot: '/repos/repo-gone',
    workspaceLabel: 'repo-gone',
    workspaceRemoved: true,
  });
  assert.deepEqual(
    runRow(removedRun, undefined, false, false).workspaceBadge,
    { label: 'repo-gone', removed: true },
    'removed Workspace badge must remain visible even when only one active Workspace remains',
  );
  assert.deepEqual(runRow(removedRun, undefined, true, true).workspaceBadge, { label: 'repo-gone', removed: true });
});

test('T181: classifyToolCategory maps known tools to registered icons and verbs and falls back safely', () => {
  assert.equal(classifyToolCategory('read').icon, 'file');
  assert.equal(classifyToolCategory('read').verb, '读取');
  assert.equal(classifyToolCategory('read').deduplicateTarget, true);
  assert.equal(classifyToolCategory('read').formatGroupCount(3), '读取了 3 个文件');

  assert.equal(classifyToolCategory('write').icon, 'file');
  assert.equal(classifyToolCategory('write').verb, '写入');
  assert.equal(classifyToolCategory('write').deduplicateTarget, true);

  assert.equal(classifyToolCategory('edit').icon, 'pencil');
  assert.equal(classifyToolCategory('edit').verb, '编辑');
  assert.equal(classifyToolCategory('edit').deduplicateTarget, true);

  assert.equal(classifyToolCategory('bash').icon, 'terminal');
  assert.equal(classifyToolCategory('bash').verb, '运行');
  assert.equal(classifyToolCategory('bash').deduplicateTarget, false);
  assert.equal(classifyToolCategory('bash').formatGroupCount(2), '运行了 2 条命令');

  assert.equal(classifyToolCategory('dev_server').icon, 'activity');
  assert.equal(classifyToolCategory('dev_server').verb, '后台服务');
  assert.equal(classifyToolCategory('dev_server').formatGroupCount(1), '启动了 1 项后台服务');

  assert.equal(classifyToolCategory('custom_mcp').category, 'other');
  assert.equal(classifyToolCategory('custom_mcp').icon, 'terminal');
  assert.equal(classifyToolCategory('custom_mcp').verb, '调用');
  assert.equal(classifyToolCategory('custom_mcp').formatGroupCount(4), '调用了 4 次工具');
});

test('T181: summarizeToolTarget, formatDurationMs, and parseToolOutputLines project clean stream data', () => {
  assert.equal(summarizeToolTarget('\n  pnpm   test   --watch \nsecond line'), 'pnpm test --watch');
  assert.equal(summarizeToolTarget('a'.repeat(130), 20), `${'a'.repeat(19)}…`);
  assert.equal(summarizeToolTarget('   '), '');

  assert.equal(formatDurationMs(null), null);
  assert.equal(formatDurationMs(-5), null);
  assert.equal(formatDurationMs(450), '<1s');
  assert.equal(formatDurationMs(1400), '1.4s');
  assert.equal(formatDurationMs(60_000), '1m');
  assert.equal(formatDurationMs(72_000), '1m 12s');

  const plain = parseToolOutputLines('hello\nworld');
  assert.equal(plain.isDiff, false);
  assert.deepEqual(plain.lines, []);

  const diff = parseToolOutputLines('--- a/f.ts\n+++ b/f.ts\n@@ -1,2 +1,2 @@\n-old\n+new\n ctx');
  assert.equal(diff.isDiff, true);
  assert.deepEqual(
    diff.lines.map((l) => [l.kind, l.prefix, l.text]),
    [
      ['plain', '', '--- a/f.ts'],
      ['plain', '', '+++ b/f.ts'],
      ['plain', '', '@@ -1,2 +1,2 @@'],
      ['del', '-', 'old'],
      ['add', '+', 'new'],
      ['context', ' ', 'ctx'],
    ],
  );
});

test('T181: projectChatToolStep computes state, exemptFromFold, drift warning, restart note, and cleared target', () => {
  const baseTool = (over: Partial<ToolCallView> = {}): ToolCallView => ({
    id: 'tc-1',
    seq: 1,
    tool: 'read',
    command: 'src/App.tsx',
    workspaceRoot: '/ws',
    executor: 'seatbelt',
    supervisorPid: 42,
    processLeader: 42,
    grant: { readWrite: ['/ws'], readOnly: [], denied: [], home: '/home', machServices: [], listen: [] },
    access: [],
    providerCallId: 'p1',
    modelCallId: 'm1',
    proposedBy: 'mr-1',
    resultRequestId: 'mr-2',
    requestedAt: 1000,
    endedAt: 2400,
    outputBytes: 120,
    state: { state: 'exited', exitCode: 0, signal: null },
    stopRequested: false,
    hostStop: null,
    collection: { state: 'collected', forced: false },
    userRelease: undefined,
    gitEffects: undefined,
    ...over,
  });

  const okStep = projectChatToolStep(baseTool(), { approvals: [], cleared: false, focused: false });
  assert.equal(okStep.state, 'ok');
  assert.equal(okStep.statusMeta, null);
  assert.equal(okStep.durationText, '1.4s');
  assert.equal(okStep.exemptFromFold, false);
  assert.equal(okStep.target, 'src/App.tsx');

  const runningStep = projectChatToolStep(
    baseTool({ id: 'tc-run', state: { state: 'running' }, endedAt: null, collection: null }),
    { approvals: [], cleared: false, focused: false },
  );
  assert.equal(runningStep.state, 'running');
  assert.equal(runningStep.exemptFromFold, true);
  assert.equal(runningStep.durationText, null);

  const failedExit = projectChatToolStep(
    baseTool({
      id: 'tc-fail',
      tool: 'bash',
      command: 'pnpm test',
      state: { state: 'exited', exitCode: 1, signal: null },
    }),
    { approvals: [], cleared: false, focused: false },
  );
  assert.equal(failedExit.state, 'failed');
  assert.equal(failedExit.statusMeta, 'exit 1');
  assert.equal(failedExit.exemptFromFold, true);

  const driftNotStarted = projectChatToolStep(
    baseTool({
      id: 'tc-drift',
      state: { state: 'notStarted', detail: '暂停期间磁盘文件已变化，需要重规划' },
      collection: null,
    }),
    { approvals: [], cleared: false, focused: false },
  );
  assert.equal(driftNotStarted.state, 'failed');
  assert.equal(driftNotStarted.statusMeta, '未执行');
  assert.equal(driftNotStarted.warningText, '暂停期间磁盘文件已变化，需要重规划');
  assert.equal(driftNotStarted.exemptFromFold, true);

  const focusedOk = projectChatToolStep(baseTool(), { approvals: [], cleared: false, focused: true });
  assert.equal(focusedOk.exemptFromFold, true);

  const clearedStep = projectChatToolStep(baseTool(), { approvals: [], cleared: true, focused: false });
  assert.equal(clearedStep.target, '内容已清理');
  assert.equal(clearedStep.cleared, true);

  const signaledStep = projectChatToolStep(
    baseTool({ id: 'tc-sig', state: { state: 'exited', exitCode: 137, signal: 9 } }),
    { approvals: [], cleared: false, focused: false },
  );
  assert.equal(signaledStep.state, 'failed');
  assert.equal(signaledStep.statusMeta, '信号 9');
  assert.equal(signaledStep.exemptFromFold, true);

  const pendingCollectionStep = projectChatToolStep(
    baseTool({
      id: 'tc-pend',
      collection: { state: 'pending', detail: '子进程尚未退出', running: [123] },
    }),
    { approvals: [], cleared: false, focused: false },
  );
  assert.equal(pendingCollectionStep.state, 'failed');
  assert.equal(pendingCollectionStep.statusMeta, '进程未收束');
  assert.equal(pendingCollectionStep.warningText, '子进程尚未退出');

  const unknownStep = projectChatToolStep(
    baseTool({ id: 'tc-unk', state: { state: 'unknown', detail: '宿主重启时失联' }, collection: null }),
    { approvals: [], cleared: false, focused: false },
  );
  assert.equal(unknownStep.state, 'failed');
  assert.equal(unknownStep.statusMeta, '结果未知');
  assert.equal(unknownStep.warningText, '宿主重启时失联');

  const approvedNew = { id: 'appr-new', state: { state: 'approved' } } as unknown as ApprovalView;
  const approvedExisting = { id: 'appr-old', state: { state: 'approved' } } as unknown as ApprovalView;
  const widenedRunningStep = projectChatToolStep(
    baseTool({
      id: 'tc-widened',
      state: { state: 'running' },
      endedAt: null,
      collection: null,
      access: [{ path: '/other', action: 'read', source: { kind: 'approval', approvalId: 'appr-old' } }],
    }),
    { approvals: [approvedExisting, approvedNew], cleared: false, focused: false },
  );
  assert.equal(widenedRunningStep.state, 'running');
  assert.match(widenedRunningStep.warningText ?? '', /授权在此命令启动后扩大.*待重启生效/);
  assert.equal(widenedRunningStep.exemptFromFold, true);

  const nonWidenedRunningStep = projectChatToolStep(
    baseTool({
      id: 'tc-not-widened',
      state: { state: 'running' },
      endedAt: null,
      collection: null,
      access: [{ path: '/other', action: 'read', source: { kind: 'approval', approvalId: 'appr-old' } }],
    }),
    { approvals: [approvedExisting], cleared: false, focused: false },
  );
  assert.equal(nonWidenedRunningStep.warningText, null);
  assert.equal(nonWidenedRunningStep.exemptFromFold, true);
});
