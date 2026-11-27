import { strict as assert } from 'node:assert';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import type { AttemptView, ExchangeRate, PriceBook, PriceRule, ReportedUsage } from '@durio/protocol';
import { attemptCost, attemptCostLines, costSummaryLines, type CostScope } from './costView.ts';

const scope: CostScope = { serviceId: 1, modelService: 'OpenDesign', modelId: 'm1', protocol: 'openai-responses' };
const T0 = Date.UTC(2026, 10, 1);
const iso = (ms: number) => new Date(ms).toISOString();

const priceRule = (over: Partial<PriceRule> = {}): PriceRule => ({
  ...scope,
  version: 1,
  currency: 'USD',
  inputPerMtok: '2',
  cachedInputPerMtok: '0.5',
  outputPerMtok: '8',
  effectiveAt: T0,
  note: 'pricing page',
  savedAt: T0,
  priceBookRevision: null,
  ...over,
});

const exchangeRate = (over: Partial<ExchangeRate> = {}): ExchangeRate => ({
  fromCurrency: 'USD',
  toCurrency: 'CNY',
  version: 1,
  rate: '7',
  effectiveAt: T0,
  note: 'bank notice',
  savedAt: T0,
  priceBookRevision: null,
  ...over,
});

const book = (rules: PriceRule[], rates: ExchangeRate[] = []): PriceBook => ({ rules, rates });

const usage = (over: Partial<ReportedUsage> = {}): ReportedUsage => ({
  raw: '{}',
  source: 'response.completed',
  inputTokens: 1000,
  cachedInputTokens: 200,
  outputTokens: 100,
  reasoningTokens: 0,
  totalTokens: 1100,
  ...over,
});

const attempt = (over: Partial<AttemptView> = {}): AttemptView => ({
  id: 'a1',
  attemptNo: 1,
  method: 'POST',
  path: '/responses',
  state: 'completed',
  recordedAt: T0 + 10,
  sentAt: T0 + 10,
  credentialVersion: null,
  priceBookRevision: null,
  httpStatus: 200,
  endedAt: T0 + 20,
  usage: { finalReport: usage(), snapshot: null, late: null },
  error: null,
  hasResponseRecord: true,
  ...over,
});

// (800 × 2 + 200 × 0.5 + 100 × 8) / 1e6 = 0.0025
const PRICED = '参考费用（估算，非实际扣款）：USD 0.0025';

test('票 75: price scope follows the stable service through a rename and never a deleted namesake', () => {
  const original = { ...scope, serviceId: 11 };
  const prices = book([{ ...priceRule(), serviceId: 11 }]);
  const renamed = { ...original, modelService: 'renamed' };
  assert.equal(attemptCost(attempt(), renamed, prices).kind, 'priced', 'a rename keeps the service price');
  const recreated = { ...original, serviceId: 12 };
  assert.equal(
    attemptCost(attempt(), recreated, prices).kind,
    'unknown',
    'a new service cannot borrow its namesake price',
  );
  assert.equal(attemptCost(attempt(), { ...original, protocol: 'another-protocol' }, prices).kind, 'unknown');
  const withOtherVersions = book([...prices.rules, { ...priceRule(), serviceId: 12, version: 99 }]);
  const own = attemptCost(attempt(), original, withOtherVersions);
  assert.equal(own.kind === 'priced' && own.revisedTo, null, 'another service version is not a price revision');
});

test('票 75: legacy rules and calls without a provable service identity stay unknown', () => {
  const legacy = book([{ ...priceRule(), serviceId: null }]);
  assert.equal(
    attemptCost(attempt(), scope, legacy).kind,
    'unknown',
    'unbound name rules never price a registered service',
  );
  for (const serviceId of [null, undefined]) {
    const cost = attemptCost(attempt(), { ...scope, serviceId: serviceId ?? null }, legacy);
    assert.equal(cost.kind, 'unknown');
    assert.match(attemptCostLines(cost).join(' '), /服务身份未知/);
  }
});

test('票 75: without an applicable price rule the cost is unknown, never 0 and never a share of the subscription', () => {
  const none = attemptCost(attempt(), scope, book([]));
  assert.deepEqual(attemptCostLines(none), [
    '参考费用：未知 · 没有在发送时生效的价格规则（不计为 0，不按订阅月费分摊）',
  ]);
  const otherModel = attemptCost(attempt(), scope, book([priceRule({ modelId: 'm2' })]));
  assert.equal(otherModel.kind, 'unknown', 'a rule for another model ID does not apply');
  const noUsage = attemptCost(
    attempt({ usage: { finalReport: null, snapshot: usage(), late: null } }),
    scope,
    book([priceRule()]),
  );
  assert.deepEqual(attemptCostLines(noUsage), ['参考费用：未知 · 最终 usage 未知（不计为 0，不按订阅月费分摊）']);
  const missingField = attemptCost(
    attempt({ usage: { finalReport: usage({ cachedInputTokens: null }), snapshot: null, late: null } }),
    scope,
    book([priceRule()]),
  );
  assert.deepEqual(attemptCostLines(missingField), [
    '参考费用：未知 · usage 缺少计价所需的字段（输入、缓存输入、输出）（不计为 0，不按订阅月费分摊）',
  ]);
});

test('票 75: an attempt is priced by the rule in effect when it was sent, with the version, time and source shown', () => {
  const rules = [priceRule(), priceRule({ version: 2, inputPerMtok: '4', effectiveAt: T0 + 100, savedAt: T0 + 100 })];
  const early = attemptCost(attempt(), scope, book(rules));
  assert.deepEqual(attemptCostLines(early), [
    PRICED,
    `价格规则 v1（OpenDesign · 服务 #1 · m1 · openai-responses，生效于 ${iso(T0)}，来源：用户配置 · pricing page）`,
    '此后价格已修订为 v2，未重估',
  ]);
  const late = attemptCost(attempt({ sentAt: T0 + 200 }), scope, book(rules));
  assert.equal(late.kind === 'priced' && late.rule.version, 2);
  assert.equal(attemptCostLines(late)[0], '参考费用（估算，非实际扣款）：USD 0.0041');
  assert.equal(attemptCostLines(late).length, 2, 'no revision note on the latest version');
  const atTheMoment = attemptCost(attempt({ sentAt: T0 }), scope, book(rules));
  assert.equal(atTheMoment.kind === 'priced' && atTheMoment.rule.version, 1, 'in effect from its very moment');
  // 列表顺序不影响选择：按生效时刻取最晚的；同一时刻生效的取版本号大的。
  const reversed = attemptCost(attempt({ sentAt: T0 + 200 }), scope, book([...rules].reverse()));
  assert.equal(reversed.kind === 'priced' && reversed.rule.version, 2);
  const sameMoment = [
    priceRule({ version: 2, effectiveAt: T0 }),
    priceRule({ version: 3, effectiveAt: T0 }),
    priceRule(),
  ];
  const tie = attemptCost(attempt(), scope, book(sameMoment));
  assert.equal(tie.kind === 'priced' && tie.rule.version, 3);
  const beforeAny = attemptCost(attempt({ sentAt: T0 - 1 }), scope, book(rules));
  assert.equal(beforeAny.kind, 'unknown', 'a rule does not reach back before it took effect');
  const neverSent = attemptCost(attempt({ sentAt: null, state: 'upstreamUnreachable' }), scope, book(rules));
  assert.equal(neverSent.kind === 'unknown' && neverSent.reason, '没有发送时刻');
});

test('票 75: a late usage report is never priced and does not change the cost of the final report', () => {
  const late = usage({ inputTokens: 9000, outputTokens: 9000, totalTokens: 18000 });
  const cost = attemptCost(
    attempt({ usage: { finalReport: usage(), snapshot: null, late } }),
    scope,
    book([priceRule()]),
  );
  assert.equal(attemptCostLines(cost)[0], PRICED);
});

test('票 75: a same-millisecond revision only prices attempts sent after it was saved', () => {
  const at = T0 + 10;
  const prices = book(
    [
      priceRule({ priceBookRevision: 1 }),
      priceRule({ version: 2, inputPerMtok: '4', effectiveAt: at, savedAt: at, priceBookRevision: 3 }),
      priceRule({ version: 3, inputPerMtok: '9', effectiveAt: at + 1, savedAt: at, priceBookRevision: 5 }),
    ],
    [
      exchangeRate({ priceBookRevision: 2 }),
      exchangeRate({ version: 2, rate: '8', effectiveAt: at, savedAt: at, priceBookRevision: 4 }),
    ],
  );
  const estimates = [2, 3, 5].map((priceBookRevision) => {
    const cost = attemptCost(attempt({ sentAt: at, priceBookRevision }), scope, prices);
    return attemptCostLines(cost).filter((line) => line.startsWith('参考费用') || line.startsWith('换算'));
  });
  const cny = (amount: string, version: number, rate: number, time: number) =>
    `换算（参考估算）：CNY ${amount} · 汇率 v${version}：1 USD = ${rate} CNY（适用于 ${iso(time)}，来源说明：bank notice）`;
  const revisedPrice = '参考费用（估算，非实际扣款）：USD 0.0041';
  assert.deepEqual(estimates, [
    [PRICED, cny('0.0175', 1, 7, T0)],
    [revisedPrice, cny('0.0287', 1, 7, T0)],
    [revisedPrice, cny('0.0328', 2, 8, at)],
  ]);
});

test('票 75: the first price and rate may fill a historical gap while legacy same-millisecond revisions stay unknown', () => {
  const at = T0 + 10;
  const original = attempt({ sentAt: at, priceBookRevision: null });
  const first = priceRule({ savedAt: at + 5, priceBookRevision: 1 });
  const firstRate = exchangeRate({ savedAt: at + 6, priceBookRevision: 2 });
  const later = priceRule({ version: 2, inputPerMtok: '4', effectiveAt: at, savedAt: at, priceBookRevision: 3 });
  const backfilled = attemptCost(original, scope, book([first, later], [firstRate]));
  assert.equal(attemptCostLines(backfilled)[0], PRICED, 'post-upgrade revisions cannot reprice pre-upgrade sends');
  assert.equal(backfilled.kind === 'priced' && backfilled.conversions[0]?.rate?.version, 1);

  const legacyRule = priceRule({ priceBookRevision: null });
  const ambiguousRule = priceRule({ version: 2, effectiveAt: at, savedAt: at, priceBookRevision: null });
  const ambiguousRate = exchangeRate({ version: 2, effectiveAt: at - 1, savedAt: at - 1, priceBookRevision: null });
  assert.match(
    attemptCostLines(attemptCost(original, scope, book([legacyRule, ambiguousRule])))[0] ?? '',
    /未知.*无法确认发送时适用的价格规则版本/,
  );
  const legacyBook = book([legacyRule], [exchangeRate(), ambiguousRate]);
  assert.match(
    attemptCostLines(attemptCost(original, scope, legacyBook)).at(-1) ?? '',
    /未知.*无法确认发送时适用的汇率版本/,
  );
  const afterUpgrade = attemptCost({ ...original, priceBookRevision: 0 }, scope, legacyBook);
  assert.equal(afterUpgrade.kind === 'priced' && afterUpgrade.conversions[0]?.rate?.version, 2);
});

test('票 75: conversion sits beside the original amount as an estimate, and is unknown without a rate in effect', () => {
  const rates = [exchangeRate(), exchangeRate({ toCurrency: 'EUR', effectiveAt: T0 + 100 })];
  const cost = attemptCost(attempt(), scope, book([priceRule()], rates));
  assert.deepEqual(attemptCostLines(cost).slice(2), [
    `换算（参考估算）：CNY 0.0175 · 汇率 v1：1 USD = 7 CNY（适用于 ${iso(T0)}，来源说明：bank notice）`,
    '换算为 EUR：未知（没有在发送时适用的 USD→EUR 汇率）',
  ]);
  assert.equal(attemptCostLines(cost)[0], PRICED, 'the original amount is kept');
});

test('票 75: a scope adds known costs per currency and names the attempts it could not price', () => {
  const rules = [
    priceRule(),
    priceRule({ modelId: 'm2', currency: 'EUR', inputPerMtok: '1', cachedInputPerMtok: '1', outputPerMtok: '1' }),
  ];
  const b = book(rules, [exchangeRate()]);
  const costs = [
    attemptCost(attempt(), scope, b),
    attemptCost(attempt({ id: 'a2' }), scope, b),
    attemptCost(attempt({ id: 'a3', usage: { finalReport: null, snapshot: null, late: null } }), scope, b),
    attemptCost(attempt({ id: 'a4' }), { ...scope, modelId: 'm2' }, b),
  ];
  assert.deepEqual(costSummaryLines(costs), [
    '参考费用（估算，非实际扣款）：USD 已知小计 0.005 · 另有 1 次 Attempt 无法计价（不计为 0，不按订阅月费分摊）',
    '参考费用（估算，非实际扣款）：EUR 已知小计 0.0011 · 另有 1 次 Attempt 无法计价（不计为 0，不按订阅月费分摊）',
    '不同币种的金额分列，不相加',
    '换算（参考估算）：USD→CNY 0.035',
    '换算为 CNY：EUR 金额未知（没有适用的 EUR→CNY 汇率）',
  ]);
  assert.deepEqual(costSummaryLines(costs.slice(0, 2)), [
    '参考费用（估算，非实际扣款）：USD 0.005',
    '换算（参考估算）：USD→CNY 0.035',
  ]);
  assert.deepEqual(costSummaryLines(costs.slice(2, 3)), [
    '参考费用：未知 · 1 次 Attempt 均无法计价（不计为 0，不按订阅月费分摊）',
  ]);
  assert.deepEqual(costSummaryLines([]), ['参考费用：没有模型调用记录']);
});

// 票 131：宿主导出的 usage.csv 按同一口径计价；两边逐条读同一张用例表。
type CaseTable = {
  defaults: { scope: CostScope; rule: PriceRule; usage: ReportedUsage; attempt: AttemptView };
  cases: {
    name: string;
    scope?: Partial<CostScope>;
    attempt?: Partial<AttemptView> & { usage?: Record<string, unknown> };
    rules: Partial<PriceRule>[];
    expect: { kind: 'priced'; currency: string; amount: string; version: number } | { kind: 'unknown'; reason: string };
  }[];
};

const table = JSON.parse(
  readFileSync(new URL('./fixtures/attemptCost.cases.json', import.meta.url), 'utf8'),
) as CaseTable;

/** 用例表里的 usage：`"USAGE"` 指默认 usage，对象在它上面覆盖。 */
const reportOf = (value: unknown): ReportedUsage | null =>
  value === null ? null : { ...table.defaults.usage, ...(value === 'USAGE' ? {} : (value as Partial<ReportedUsage>)) };

for (const c of table.cases) {
  test(`票 131 共用计价用例：${c.name}`, () => {
    const { usage: over, ...rest } = c.attempt ?? {};
    const base = { ...table.defaults.attempt.usage, ...over } as Record<string, unknown>;
    const view: AttemptView = {
      ...table.defaults.attempt,
      ...rest,
      usage: { finalReport: reportOf(base.finalReport), snapshot: reportOf(base.snapshot), late: reportOf(base.late) },
    };
    const rules = c.rules.map((r) => ({ ...table.defaults.rule, ...r }));
    const cost = attemptCost(view, { ...table.defaults.scope, ...c.scope }, book(rules));
    const seen =
      cost.kind === 'priced'
        ? {
            kind: cost.kind,
            currency: cost.currency,
            amount: cost.amount.toFixed(8).replace(/\.?0+$/, ''),
            version: cost.rule.version,
          }
        : { kind: cost.kind, reason: cost.reason };
    assert.deepEqual(seen, c.expect);
  });
}
