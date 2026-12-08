import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { PriceBook, SavedModelSettings } from '@durio/protocol';
import {
  answerNotice,
  priceBookLines,
  priceBookRateRows,
  priceBookRuleRows,
  priceRuleRequest,
  rateRequest,
  RULE_FORM,
  RATE_FORM,
  savePrice,
  priceTarget,
} from './priceBookView.ts';

const saved: SavedModelSettings = {
  revision: 3,
  savedAt: 1,
  serviceId: 11,
  state: 'enabled',
  settings: { label: 'OpenDesign', baseUrl: 'https://example.invalid/v1', modelId: 'm1', credentialName: 'synthetic' },
};
const T0 = Date.UTC(2026, 10, 1, 8);

test('票 75: the price rule form becomes a request; a blank time means from now and a bad time is not sent', () => {
  const form = {
    ...RULE_FORM,
    modelId: 'm1',
    currency: 'USD',
    inputPerMtok: '2',
    cachedInputPerMtok: '0.5',
    outputPerMtok: '8',
    note: 'pricing page',
  };
  assert.equal(RULE_FORM.protocol, 'openai-responses');
  assert.deepEqual(priceRuleRequest(form, saved), {
    request: {
      serviceId: 11,
      modelId: 'm1',
      protocol: 'openai-responses',
      currency: 'USD',
      inputPerMtok: '2',
      cachedInputPerMtok: '0.5',
      outputPerMtok: '8',
      effectiveAt: null,
      note: 'pricing page',
    },
  });
  const timed = priceRuleRequest({ ...form, effectiveAt: '2026-11-01T08:00:00Z' }, saved);
  assert.equal('request' in timed && timed.request.effectiveAt, T0);
  assert.equal(priceTarget(undefined), null);
  assert.equal(priceTarget({ ...saved, state: 'deleted' }), null);
  assert.equal(priceTarget({ ...saved, state: 'disabled' })?.serviceId, saved.serviceId);
  assert.ok('error' in priceRuleRequest(form, null));
  assert.deepEqual(priceRuleRequest({ ...form, effectiveAt: 'yesterday' }, saved), {
    error: '生效时刻无法识别：请用 2026-11-06T10:00:00Z 这样的格式，或留空表示从保存时刻生效',
  });
});

test('票 75: the exchange rate form becomes a request the same way', () => {
  const form = { ...RATE_FORM, fromCurrency: 'USD', toCurrency: 'CNY', rate: '7.1', note: 'bank notice' };
  assert.deepEqual(rateRequest(form), {
    request: { fromCurrency: 'USD', toCurrency: 'CNY', rate: '7.1', effectiveAt: null, note: 'bank notice' },
  });
  assert.ok('error' in rateRequest({ ...form, effectiveAt: 'soon' }));
});

test('票 75: every saved version is listed with its scope, unit prices, time and user-configured source', () => {
  const book: PriceBook = {
    rules: [
      {
        serviceId: 11,
        modelService: 'OpenDesign',
        modelId: 'm1',
        protocol: 'openai-responses',
        version: 1,
        currency: 'USD',
        inputPerMtok: '2',
        cachedInputPerMtok: '0.5',
        outputPerMtok: '8',
        effectiveAt: T0,
        note: '',
        savedAt: T0,
        priceBookRevision: null,
      },
    ],
    rates: [
      {
        fromCurrency: 'USD',
        toCurrency: 'CNY',
        version: 2,
        rate: '7.1',
        effectiveAt: T0,
        note: 'bank',
        savedAt: T0,
        priceBookRevision: null,
      },
    ],
  };
  assert.deepEqual(priceBookLines(book), {
    rules: [
      'v1 · OpenDesign · 服务 #11 · m1 · openai-responses · 每百万 token：输入 2 / 缓存输入 0.5 / 输出 8 USD · 生效于 2026-11-01T08:00:00.000Z · 来源：用户配置',
    ],
    rates: ['v2 · 1 USD = 7.1 CNY · 适用于 2026-11-01T08:00:00.000Z · 来源说明：bank'],
  });
  assert.deepEqual(priceBookLines({ rules: [], rates: [] }), {
    rules: ['还没有价格规则：参考费用显示为未知'],
    rates: ['还没有汇率：不做换算'],
  });
  const [first] = book.rules;
  assert.ok(first);
  assert.match(
    priceBookLines({ ...book, rules: [{ ...first, serviceId: null }] }).rules.join(' '),
    /旧规则服务身份未绑定，不参与估算/,
  );
});

test('票 75: the host answer is shown as recorded or as the reason it was refused', () => {
  assert.deepEqual(answerNotice({ kind: 'saved', book: { rules: [], rates: [] } }), {
    ok: true,
    text: '已记下新版本；旧版本保持不变',
  });
  assert.deepEqual(answerNotice({ kind: 'refused', reason: '币种须为三位大写字母（如 USD）' }), {
    ok: false,
    text: '没有记下：币种须为三位大写字母（如 USD）',
  });
});

test('票 75: a form is sent only when it parses; the answer, the new book or the failure comes back to show', async () => {
  const calls: unknown[] = [];
  const book: PriceBook = { rules: [], rates: [] };
  const call = async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
    calls.push([command, args]);
    if (command === 'save_exchange_rate') throw new Error('host gone');
    return { kind: 'saved', book } as T;
  };
  assert.deepEqual(await savePrice(call, 'save_price_rule', { error: 'bad time' }), {
    notice: { ok: false, text: 'bad time' },
    book: null,
  });
  assert.deepEqual(calls, [], 'nothing is sent');
  const rule = priceRuleRequest({ ...RULE_FORM, modelId: 'm1' }, saved);
  assert.deepEqual(await savePrice(call, 'save_price_rule', rule), {
    notice: { ok: true, text: '已记下新版本；旧版本保持不变' },
    book,
  });
  assert.deepEqual(calls, [['save_price_rule', { rule: 'request' in rule && rule.request }]]);
  const rate = rateRequest(RATE_FORM);
  assert.deepEqual(await savePrice(call, 'save_exchange_rate', rate), {
    notice: { ok: false, text: '没有记下：Error: host gone' },
    book: null,
  });
  assert.deepEqual(calls[1], ['save_exchange_rate', { rate: 'request' in rate && rate.request }]);
});

test('priceBookRuleRows and priceBookRateRows project table cells with fallbacks', () => {
  assert.deepEqual(priceBookRuleRows({ rules: [], rates: [] }), []);
  assert.deepEqual(priceBookRateRows({ rules: [], rates: [] }), []);

  const book: PriceBook = {
    rules: [
      {
        version: 2,
        serviceId: 7,
        modelService: 'OpenDesign',
        modelId: 'gpt-5',
        protocol: 'openai-responses',
        currency: 'USD',
        inputPerMtok: '2.5',
        cachedInputPerMtok: '0.5',
        outputPerMtok: '10',
        effectiveAt: Date.parse('2026-11-06T10:00:00Z'),
        savedAt: 1,
        priceBookRevision: 1,
        note: '',
      },
    ],
    rates: [
      {
        version: 1,
        fromCurrency: 'USD',
        toCurrency: 'CNY',
        rate: '7.2',
        effectiveAt: Date.parse('2026-11-06T10:00:00Z'),
        savedAt: 1,
        priceBookRevision: 1,
        note: '',
      },
    ],
  };

  assert.deepEqual(priceBookRuleRows(book), [
    {
      version: 'v2',
      service: 'OpenDesign（服务 #7）',
      modelProtocol: 'gpt-5 · openai-responses',
      pricing: '2.5 / 0.5 / 10 USD',
      effectiveAt: '2026-11-06T10:00:00.000Z',
      note: '用户配置',
    },
  ]);
  assert.deepEqual(priceBookRateRows(book), [
    {
      version: 'v1',
      pair: '1 USD → CNY',
      rate: '7.2',
      effectiveAt: '2026-11-06T10:00:00.000Z',
      note: '—',
    },
  ]);
});
