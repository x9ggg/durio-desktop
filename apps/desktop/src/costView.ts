// 票 75：参考费用与可选换算（票 15「价格、订阅额度与换算」；HITL Q1–Q3 采用 A）。
// - 每个 Attempt 只按最终 usage 报告与它发送时刻生效的价格规则版本计价；迟到报告、部分快照不计价。
// - 有更新版本时只提示「已修订、未重估」，不改写已计价的金额。
// - 换算与原额并列，标为参考估算；没有在发送时适用的汇率时为未知。不同币种不相加，订阅月费不分摊。
import type { AttemptView, ExchangeRate, PriceBook, PriceRule } from '@durio/protocol';

/** 价格规则的作用范围：Run 的 Binding 上的服务、实际 model ID 与协议。 */
export interface CostScope {
  serviceId: number | null;
  modelService: string;
  modelId: string;
  protocol: string;
}

/** 换算到一个币种：有适用汇率时的金额，否则未知（两者都为 null）。 */
export type Conversion =
  { to: string; rate: ExchangeRate; amount: number } | { to: string; rate: null; amount: null; reason: string };

export type AttemptCost =
  | { kind: 'unknown'; reason: string }
  | {
      kind: 'priced';
      currency: string;
      amount: number;
      rule: PriceRule;
      revisedTo: number | null;
      conversions: Conversion[];
    };

const NOT_ZERO = '（不计为 0，不按订阅月费分摊）';
const ESTIMATE = '参考费用（估算，非实际扣款）';
const UNCONFIRMED = Symbol();

const iso = (ms: number) => new Date(ms).toISOString();

/** 金额至多 8 位小数，去掉末尾的 0。 */
const money = (amount: number) => amount.toFixed(8).replace(/\.?0+$/, '');

type PricingVersion = Pick<PriceRule, 'effectiveAt' | 'version' | 'savedAt' | 'priceBookRevision'>;
type PricingSend = Pick<AttemptView, 'priceBookRevision'> & { sentAt: number };

function couldApply(version: PricingVersion, send: PricingSend): boolean {
  if (version.effectiveAt > send.sentAt) return false;
  if (version.version === 1) return true; // 首版可填补历史缺口。
  if (version.priceBookRevision === null) {
    return send.priceBookRevision !== null || version.savedAt <= send.sentAt;
  }
  return send.priceBookRevision !== null && version.priceBookRevision <= send.priceBookRevision;
}

/** 在发送时已保存且生效的版本中，取生效最晚的。同一时刻生效时取版本号最大的。 */
function inEffect<T extends PricingVersion>(
  versions: T[],
  send: PricingSend,
  legacySaveClock: 'underLock' | 'beforeLock',
): T | typeof UNCONFIRMED | undefined {
  const version = versions
    .filter((v) => couldApply(v, send))
    .sort((a, b) => a.effectiveAt - b.effectiveAt || a.version - b.version)
    .at(-1);
  if (!version || version.version === 1 || send.priceBookRevision !== null) return version;
  // 旧汇率在等待核心库锁前取时，旧价格则仅在同毫秒时无法确认先后。
  return legacySaveClock === 'beforeLock' || version.savedAt === send.sentAt ? UNCONFIRMED : version;
}

export function attemptCost(attempt: AttemptView, scope: CostScope, book: PriceBook): AttemptCost {
  const tokens = billable(attempt);
  if ('reason' in tokens) return { kind: 'unknown', reason: tokens.reason };
  if (scope.serviceId == null) return { kind: 'unknown', reason: '原调用的服务身份未知，不能按名称匹配价格' };
  const versions = book.rules.filter(
    (r) => r.serviceId === scope.serviceId && r.modelId === scope.modelId && r.protocol === scope.protocol,
  );
  const rule = inEffect(versions, tokens, 'underLock');
  if (!rule || rule === UNCONFIRMED) {
    return { kind: 'unknown', reason: rule ? '无法确认发送时适用的价格规则版本' : '没有在发送时生效的价格规则' };
  }
  const amount =
    ((tokens.input - tokens.cached) * Number(rule.inputPerMtok) +
      tokens.cached * Number(rule.cachedInputPerMtok) +
      tokens.output * Number(rule.outputPerMtok)) /
    1e6;
  const latest = Math.max(...versions.map((v) => v.version));
  return {
    kind: 'priced',
    currency: rule.currency,
    amount,
    rule,
    revisedTo: latest > rule.version ? latest : null,
    conversions: convert(amount, rule.currency, book.rates, tokens),
  };
}

/** 计价所需的事实：最终 usage 报告中的输入、缓存输入、输出与发送时刻；缺一项时说明原因。 */
function billable(
  attempt: AttemptView,
): { reason: string } | ({ input: number; cached: number; output: number } & PricingSend) {
  const final = attempt.usage.finalReport;
  if (!final) return { reason: '最终 usage 未知' };
  const { inputTokens: input, cachedInputTokens: cached, outputTokens: output } = final;
  if (input === null || cached === null || output === null) {
    return { reason: 'usage 缺少计价所需的字段（输入、缓存输入、输出）' };
  }
  if (attempt.sentAt === null) return { reason: '没有发送时刻' };
  return { input, cached, output, sentAt: attempt.sentAt, priceBookRevision: attempt.priceBookRevision };
}

/** 换算到汇率中出现过的每个其他币种：按发送时刻适用的版本；没有适用汇率时为未知。 */
function convert(amount: number, from: string, rates: ExchangeRate[], send: PricingSend): Conversion[] {
  const targets = [...new Set(rates.map((r) => r.toCurrency))].filter((t) => t !== from);
  return targets.map((to) => {
    const rate = inEffect(
      rates.filter((r) => r.fromCurrency === from && r.toCurrency === to),
      send,
      'beforeLock',
    );
    if (!rate || rate === UNCONFIRMED) {
      const reason = rate ? '无法确认发送时适用的汇率版本' : `没有在发送时适用的 ${from}→${to} 汇率`;
      return { to, rate: null, amount: null, reason };
    }
    return { to, rate, amount: amount * Number(rate.rate) };
  });
}

export function attemptCostLines(cost: AttemptCost): string[] {
  if (cost.kind === 'unknown') return [`参考费用：未知 · ${cost.reason}${NOT_ZERO}`];
  const { rule } = cost;
  const note = rule.note ? ` · ${rule.note}` : '';
  return [
    `${ESTIMATE}：${cost.currency} ${money(cost.amount)}`,
    `价格规则 v${rule.version}（${rule.modelService} · 服务 #${rule.serviceId} · ${rule.modelId} · ${rule.protocol}，生效于 ${iso(rule.effectiveAt)}，来源：用户配置${note}）`,
    ...(cost.revisedTo === null ? [] : [`此后价格已修订为 v${cost.revisedTo}，未重估`]),
    ...cost.conversions.map((c) =>
      c.rate === null
        ? `换算为 ${c.to}：未知（${c.reason}）`
        : `换算（参考估算）：${c.to} ${money(c.amount)} · 汇率 v${c.rate.version}：1 ${cost.currency} = ${c.rate.rate} ${c.to}（适用于 ${iso(c.rate.effectiveAt)}，来源说明：${c.rate.note}）`,
    ),
  ];
}

type Priced = Extract<AttemptCost, { kind: 'priced' }>;

/** 一个范围（请求或 Task）的参考费用：按币种分列已知小计与无法计价的 Attempt 数，再按币种对列出换算。 */
export function costSummaryLines(costs: AttemptCost[]): string[] {
  if (costs.length === 0) return ['参考费用：没有模型调用记录'];
  const priced = costs.filter((c): c is Priced => c.kind === 'priced');
  const unknown = costs.length - priced.length;
  if (priced.length === 0) return [`参考费用：未知 · ${unknown} 次 Attempt 均无法计价${NOT_ZERO}`];
  const currencies = [...new Set(priced.map((c) => c.currency))];
  const totals = currencies.map((currency) => {
    const total = money(sum(priced.filter((c) => c.currency === currency).map((c) => c.amount)));
    return unknown === 0
      ? `${ESTIMATE}：${currency} ${total}`
      : `${ESTIMATE}：${currency} 已知小计 ${total} · 另有 ${unknown} 次 Attempt 无法计价${NOT_ZERO}`;
  });
  return [
    ...totals,
    ...(currencies.length > 1 ? ['不同币种的金额分列，不相加'] : []),
    ...currencies.flatMap((currency) =>
      conversionLines(
        priced.filter((c) => c.currency === currency),
        currency,
      ),
    ),
  ];
}

const sum = (values: number[]) => values.reduce((a, b) => a + b, 0);

function conversionLines(costs: Priced[], from: string): string[] {
  const targets = [...new Set(costs.flatMap((c) => c.conversions.map((v) => v.to)))];
  return targets.map((to) => {
    const amounts = costs.flatMap((c) => c.conversions.filter((v) => v.to === to).map((v) => v.amount));
    const known = amounts.filter((a): a is number => a !== null);
    const missing = amounts.length - known.length;
    const total = money(sum(known));
    if (known.length === 0) return `换算为 ${to}：${from} 金额未知（没有适用的 ${from}→${to} 汇率）`;
    if (missing === 0) return `换算（参考估算）：${from}→${to} ${total}`;
    return `换算（参考估算）：${from}→${to} 已知小计 ${total} · 另有 ${missing} 次没有适用汇率`;
  });
}
