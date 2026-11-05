// 票 75：模型服务面板中价格规则与汇率的录入与列表（HITL Q1、Q2 采用 A）。校验在宿主（系统边界）；这里只把表单
// 变成请求、解析生效时刻，并把已保存的版本与宿主的答复写成文字。
import type { NewExchangeRate, NewPriceRule, PriceBook, PriceBookAnswer } from '@durio/protocol';
import type { Call } from './usageView.ts';

export type RuleForm = Record<keyof Omit<NewPriceRule, 'effectiveAt'>, string> & { effectiveAt: string };
export type RateForm = Record<keyof Omit<NewExchangeRate, 'effectiveAt'>, string> & { effectiveAt: string };

export const RULE_FORM: RuleForm = {
  modelService: '',
  modelId: '',
  protocol: 'openai-responses',
  currency: '',
  inputPerMtok: '',
  cachedInputPerMtok: '',
  outputPerMtok: '',
  effectiveAt: '',
  note: '',
};
export const RATE_FORM: RateForm = { fromCurrency: '', toCurrency: '', rate: '', effectiveAt: '', note: '' };

const BAD_TIME = '生效时刻无法识别：请用 2026-11-06T10:00:00Z 这样的格式，或留空表示从保存时刻生效';

const iso = (ms: number) => new Date(ms).toISOString();

/** 表单变成请求：生效时刻留空为 null（从保存时刻生效），无法解析时不成请求。 */
function timed<F extends { effectiveAt: string }>(form: F) {
  const text = form.effectiveAt.trim();
  const effectiveAt = text === '' ? null : Date.parse(text);
  return Number.isNaN(effectiveAt) ? { error: BAD_TIME } : { request: { ...form, effectiveAt } };
}

export const priceRuleRequest = (form: RuleForm): { request: NewPriceRule } | { error: string } => timed(form);

export const rateRequest = (form: RateForm): { request: NewExchangeRate } | { error: string } => timed(form);

export function priceBookLines(book: PriceBook): { rules: string[]; rates: string[] } {
  const rules = book.rules.map((r) => {
    const note = r.note ? ` · ${r.note}` : '';
    return (
      `v${r.version} · ${r.modelService} · ${r.modelId} · ${r.protocol} · 每百万 token：输入 ${r.inputPerMtok} / ` +
      `缓存输入 ${r.cachedInputPerMtok} / 输出 ${r.outputPerMtok} ${r.currency} · 生效于 ${iso(r.effectiveAt)} · 来源：用户配置${note}`
    );
  });
  const rates = book.rates.map(
    (r) =>
      `v${r.version} · 1 ${r.fromCurrency} = ${r.rate} ${r.toCurrency} · 适用于 ${iso(r.effectiveAt)} · 来源说明：${r.note}`,
  );
  return {
    rules: rules.length ? rules : ['还没有价格规则：参考费用显示为未知'],
    rates: rates.length ? rates : ['还没有汇率：不做换算'],
  };
}

export function answerNotice(answer: PriceBookAnswer): { ok: boolean; text: string } {
  return answer.kind === 'saved'
    ? { ok: true, text: '已记下新版本；旧版本保持不变' }
    : { ok: false, text: `没有记下：${answer.reason}` };
}

/** 表单能解析时交给宿主保存；交回要显示的答复，以及保存后的全部版本（没有保存时为 null）。 */
export async function savePrice(
  call: Call,
  command: 'save_price_rule' | 'save_exchange_rate',
  built: { request: NewPriceRule | NewExchangeRate } | { error: string },
): Promise<{ notice: { ok: boolean; text: string }; book: PriceBook | null }> {
  if ('error' in built) return { notice: { ok: false, text: built.error }, book: null };
  const key = command === 'save_price_rule' ? 'rule' : 'rate';
  try {
    const answer = await call<PriceBookAnswer>(command, { [key]: built.request });
    return { notice: answerNotice(answer), book: answer.kind === 'saved' ? answer.book : null };
  } catch (e) {
    return { notice: { ok: false, text: `没有记下：${String(e)}` }, book: null };
  }
}
