import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { AttemptView, ModelRequestView, PriceBook, PriceRule, ReportedUsage } from '@durio/protocol';
import type { CostScope } from './costView.ts';
import { readTaskUsage, requestUsage, taskUsage, usageSummaryToStatItems } from './usageView.ts';

const reported = (over: Partial<ReportedUsage>): ReportedUsage => ({
  raw: '{}',
  source: 'response.completed',
  inputTokens: null,
  cachedInputTokens: null,
  outputTokens: null,
  reasoningTokens: null,
  totalTokens: null,
  ...over,
});

const full = (input: number, output: number) =>
  reported({
    inputTokens: input,
    cachedInputTokens: 0,
    outputTokens: output,
    reasoningTokens: 0,
    totalTokens: input + output,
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

const request = (attempts: AttemptView[], seq = 1): ModelRequestView => ({
  id: `m${seq}`,
  seq,
  attempts,
  sourceToolCallIds: [],
});

const SCOPE: CostScope = { serviceId: 1, modelService: 'OpenDesign', modelId: 'm1', protocol: 'openai-responses' };
const NO_BOOK: PriceBook = { rules: [], rates: [] };
const run = (requests: ModelRequestView[], scope: CostScope = SCOPE) => ({ scope, requests });
const usdRule = (over: Partial<PriceRule> = {}): PriceRule => ({
  ...SCOPE,
  version: 1,
  currency: 'USD',
  inputPerMtok: '1000',
  cachedInputPerMtok: '1000',
  outputPerMtok: '1000',
  effectiveAt: 0,
  note: '',
  savedAt: 0,
  priceBookRevision: null,
  ...over,
});

const row = (summary: { rows: [string, string][] }, label: string) => summary.rows.find(([l]) => l === label)?.[1];

test('票 75: a request whose attempts all reported every field shows complete totals; a reported zero stays 0', () => {
  const summary = requestUsage(
    request([
      attempt({ id: 'a1', state: 'httpError', usage: { finalReport: full(10, 0), snapshot: null, late: null } }),
      attempt({ id: 'a2', attemptNo: 2, usage: { finalReport: full(12, 5), snapshot: null, late: null } }),
    ]),
    SCOPE,
    NO_BOOK,
  );
  assert.equal(summary.scope, '请求 #1 · 2 次 Attempt（重试计入同一请求）');
  assert.equal(summary.coverage, '2 次 Attempt 都有最终 usage 报告');
  assert.deepEqual(summary.rows, [
    ['输入', '22'],
    ['其中缓存', '0'],
    ['输出', '5'],
    ['其中推理', '0'],
    ['合计', '27'],
  ]);
});

test('票 75: missing usage is unknown, never zero; known values are a subtotal that names what it lacks', () => {
  const summary = requestUsage(
    request([
      attempt({
        id: 'a1',
        usage: { finalReport: reported({ inputTokens: 7, outputTokens: 2 }), snapshot: null, late: null },
      }),
      attempt({
        id: 'a2',
        attemptNo: 2,
        state: 'streamInterrupted',
        usage: {
          finalReport: null,
          snapshot: reported({ source: 'response.in_progress', inputTokens: 9 }),
          late: null,
        },
      }),
      attempt({ id: 'a3', attemptNo: 3, state: 'unrecorded' }),
      attempt({ id: 'a4', attemptNo: 4, state: 'inFlight' }),
    ]),
    SCOPE,
    NO_BOOK,
  );
  assert.equal(
    summary.coverage,
    '4 次 Attempt 中 1 次有最终 usage 报告；3 次用量未知（1 次只有部分值，未计入；1 次进行中；1 次宿主退出时未记录）',
  );
  // 部分值（快照里的 9）不进小计；只有一次报告了输入，小计不冒充完整总量。
  assert.equal(row(summary, '输入'), '已知小计 7 · 另有 3 次 Attempt 未知');
  assert.equal(row(summary, '其中缓存'), '未知');
  assert.equal(row(summary, '合计'), '未知');
});

test('票 75: a final report that leaves a field out makes that field a subtotal even when every attempt reported', () => {
  const summary = requestUsage(
    request([
      attempt({ id: 'a1', usage: { finalReport: full(3, 1), snapshot: null, late: null } }),
      attempt({
        id: 'a2',
        attemptNo: 2,
        usage: { finalReport: reported({ inputTokens: 4 }), snapshot: null, late: null },
      }),
    ]),
    SCOPE,
    NO_BOOK,
  );
  assert.equal(row(summary, '输入'), '7');
  assert.equal(row(summary, '输出'), '已知小计 1 · 另有 1 次 Attempt 未知');
});

test('票 75: late reports and partial snapshots are not added on top of the final values', () => {
  const summary = requestUsage(
    request([
      attempt({
        usage: {
          finalReport: full(10, 4),
          snapshot: reported({ source: 'response.in_progress', inputTokens: 10, outputTokens: 2 }),
          late: reported({ source: 'response.completed', outputTokens: 6 }),
        },
      }),
    ]),
    SCOPE,
    NO_BOOK,
  );
  assert.equal(row(summary, '输出'), '4');
  assert.equal(row(summary, '合计'), '14');
  assert.equal(summary.late, '1 次 Attempt 有迟到报告（未采用，不计入上面的值）');
  assert.equal(
    requestUsage(request([attempt({ usage: { finalReport: full(1, 1), snapshot: null, late: null } })]), SCOPE, NO_BOOK)
      .late,
    null,
  );
});

test('票 75: the reference cost is unknown without a price rule, never zero and never a share of the subscription', () => {
  const summary = requestUsage(
    request([attempt({ usage: { finalReport: full(1, 1), snapshot: null, late: null } })]),
    SCOPE,
    NO_BOOK,
  );
  assert.deepEqual(summary.cost, ['参考费用：未知 · 1 次 Attempt 均无法计价（不计为 0，不按订阅月费分摊）']);
});

test('票 75: the task scope adds every request of every run once, and says how many runs and requests it covers', () => {
  const runs = [
    run([request([attempt({ id: 'a1', usage: { finalReport: full(5, 1), snapshot: null, late: null } })], 1)]),
    run(
      [
        request([attempt({ id: 'b1', usage: { finalReport: full(6, 2), snapshot: null, late: null } })], 1),
        request([attempt({ id: 'b2', state: 'upstreamUnreachable', httpStatus: null, sentAt: null })], 2),
      ],
      { ...SCOPE, modelId: 'm2' },
    ),
  ];
  const summary = taskUsage(runs, { rules: [usdRule()], rates: [] });
  assert.equal(summary.scope, 'Task 范围 · 2 个 Run · 3 次请求 · 3 次 Attempt');
  assert.equal(row(summary, '输入'), '已知小计 11 · 另有 1 次 Attempt 未知');
  assert.equal(summary.coverage, '3 次 Attempt 中 2 次有最终 usage 报告；1 次用量未知（1 次服务商未返回）');
  // 每个 Run 按自己的 Binding 取价格规则：只有 m1 有规则，(5 + 1) × 1000 / 1e6 = 0.006。
  assert.deepEqual(summary.cost, [
    '参考费用（估算，非实际扣款）：USD 已知小计 0.006 · 另有 2 次 Attempt 无法计价（不计为 0，不按订阅月费分摊）',
  ]);
});

test('票 75: a scope without any model call says so instead of showing zero usage', () => {
  const summary = taskUsage([run([])], NO_BOOK);
  assert.deepEqual(summary.cost, ['参考费用：没有模型调用记录']);
  assert.equal(summary.coverage, '没有模型调用记录');
  assert.ok(summary.rows.every(([, value]) => value === '无记录'));
});

test('票 75、132: the task scope is read from every run of the selected run’s task, asked of the host by the task', async () => {
  const calls: string[] = [];
  const call = async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
    calls.push(`${command} ${String(args?.runId ?? args?.taskId)}`);
    if (command === 'task_runs') {
      return [
        { id: 'r1', taskId: 't1' },
        { id: 'r3', taskId: 't1' },
      ] as T;
    }
    if (command === 'task_history_gaps') return [] as T;
    const usage = { finalReport: full(2, 1), snapshot: null, late: null };
    const binding = SCOPE;
    return (args?.runId === 'r1' ? { binding, modelRequests: [request([attempt({ usage })])] } : null) as T;
  };
  const summary = await readTaskUsage('t1', call, { rules: [usdRule()], rates: [] });
  assert.deepEqual(calls, ['task_runs t1', 'task_history_gaps t1', 'run_detail r1', 'run_detail r3']);
  assert.equal(summary.history, null, 'no erasure touched this task');
  // r3 读不到 Trace：仍计为一个 Run，但没有可汇总的请求。
  assert.equal(summary.scope, 'Task 范围 · 2 个 Run · 1 次请求 · 1 次 Attempt');
  assert.equal(row(summary, '合计'), '3');
  assert.deepEqual(summary.cost, ['参考费用（估算，非实际扣款）：USD 0.003']);
});

test('票 130: a task some of whose runs were erased reads its totals as incomplete, with no amounts for what is gone', async () => {
  const gap = { workspaceId: 'w1', taskIds: ['t1'], from: 1, to: 2, erasedAt: 3 };
  const call = async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
    if (command === 'task_runs') return [{ id: 'r1', taskId: 't1' }] as T;
    if (command === 'task_history_gaps') return (args?.taskId === 't1' ? [gap, gap] : []) as T;
    const usage = { finalReport: full(2, 1), snapshot: null, late: null };
    return { binding: SCOPE, modelRequests: [request([attempt({ usage })])] } as T;
  };
  const summary = await readTaskUsage('t1', call, NO_BOOK);
  assert.equal(summary.history, '历史不完整：这个 Task 有 Run 已彻底清除（2 次），合计不含它们');
  assert.equal(row(summary, '合计'), '3', 'what remains is still summed');
});

test('T184: usageSummaryToStatItems projects StatList items while strictly preserving missing != 0', () => {
  const missingSummary = requestUsage(
    request([attempt({ state: 'upstreamUnreachable', httpStatus: null, sentAt: null })]),
    SCOPE,
    NO_BOOK,
  );
  const missingItems = usageSummaryToStatItems(missingSummary);
  const statRows = missingItems.filter((item) => item.kind !== 'sep');
  for (const item of statRows) {
    assert.notEqual(item.value, '0', `missing metric ${item.label} must never be coerced to 0`);
  }
  assert.ok(
    missingItems.some((item) => item.kind === 'sep'),
    'must insert separator between counts and coverage/cost',
  );
  assert.ok(statRows.some((item) => item.label === '已知输入 tokens' && item.value === '未知'));
  assert.ok(statRows.some((item) => item.label === '用量覆盖与缺失' && String(item.value).includes('服务商未返回')));

  const noRecordSummary = taskUsage([run([])], NO_BOOK);
  const noRecordItems = usageSummaryToStatItems(noRecordSummary);
  assert.ok(noRecordItems.some((item) => item.kind !== 'sep' && item.label === '已知合计' && item.value === '无记录'));

  const partialSummary = taskUsage(
    [
      run([request([attempt({ id: 'a1', usage: { finalReport: full(5, 1), snapshot: null, late: full(9, 9) } })], 1)]),
      run([request([attempt({ id: 'b1', state: 'upstreamUnreachable', httpStatus: null, sentAt: null })], 1)]),
    ],
    { rules: [usdRule()], rates: [] },
    [{ workspaceId: 'w1', taskIds: ['t1'], from: 1, to: 2, erasedAt: 3 }],
  );
  const partialItems = usageSummaryToStatItems(partialSummary, ['价格规则 v1（2026-01-01）']);
  const partialStats = partialItems.filter((item) => item.kind !== 'sep');
  assert.ok(partialStats.some((item) => item.label === '已知输入 tokens' && String(item.value).includes('已知小计 5')));
  assert.ok(partialStats.some((item) => item.label === '迟到报告' && String(item.value).includes('迟到报告')));
  assert.ok(
    partialStats.some((item) => item.label === '参考费用' && item.hint === '价格规则 v1（2026-01-01）'),
    'must attach extra cost version lines as hint',
  );
  assert.ok(partialStats.some((item) => item.label === '历史缺口' && String(item.value).includes('历史不完整')));
  assert.ok(
    partialStats.some((item) => item.label === '其中缓存'),
    'unmapped labels pass through unchanged',
  );

  const multiCostItems = usageSummaryToStatItems({ ...partialSummary, cost: ['USD 0.01', 'CNY 0.07'] }, [
    '价格规则 v1',
  ]).filter((item) => item.kind !== 'sep');
  const cost1 = multiCostItems.find((item) => item.id === 'cost-0');
  const cost2 = multiCostItems.find((item) => item.id === 'cost-1');
  assert.equal(cost1?.label, '参考费用');
  assert.equal(cost1?.hint, '价格规则 v1');
  assert.equal(cost2?.label, '参考费用 (2)');
  assert.equal(cost2?.hint, undefined);

  const emptyHintCost = usageSummaryToStatItems(partialSummary, []).find((item) => item.id === 'cost-0');
  assert.equal(emptyHintCost && emptyHintCost.kind !== 'sep' ? emptyHintCost.hint : 'bad', undefined);
});
