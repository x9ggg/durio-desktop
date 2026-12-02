// 票 75：模型服务面板中的参考价格规则与汇率（HITL Q1、Q2 采用 A）。只追加：保存即成为新版本，旧版本保持不变；
// 来源是用户配置，不是服务商账单。保存后通知 Trace 重新读取价格（PRICE_BOOK_CHANGED）。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import type { PriceBook, SavedModelSettings } from '@durio/protocol';
import {
  priceBookLines,
  priceRuleRequest,
  priceTarget,
  rateRequest,
  RATE_FORM,
  RULE_FORM,
  savePrice,
  type RateForm,
  type RuleForm,
} from './priceBookView.ts';
import { Button } from './ui/index.ts';

/** 价格规则或汇率保存后在 window 上派发，Trace 据此重新读取。 */
export const PRICE_BOOK_CHANGED = 'durio:price-book-changed';

const RULE_FIELDS: [keyof RuleForm, string][] = [
  ['modelId', 'model ID'],
  ['protocol', '协议'],
  ['currency', '币种（如 USD）'],
  ['inputPerMtok', '输入 / 百万 token'],
  ['cachedInputPerMtok', '缓存输入 / 百万 token'],
  ['outputPerMtok', '输出 / 百万 token'],
  ['effectiveAt', '生效时刻（留空为现在）'],
  ['note', '依据说明'],
];

const RATE_FIELDS: [keyof RateForm, string][] = [
  ['fromCurrency', '原币种'],
  ['toCurrency', '目标币种'],
  ['rate', '汇率（1 原币种 = ? 目标币种）'],
  ['effectiveAt', '适用时刻（留空为现在）'],
  ['note', '来源说明'],
];

type Notice = { ok: boolean; text: string };

const TONE: Record<string, string> = { true: 'text-ok', false: 'text-err' };

/** 显示宿主的答复；保存了新版本时换上全部版本，并通知 Trace 重新读取。 */
function applySaved(setNotice: (n: Notice) => void, setBook: (b: PriceBook) => void) {
  return (saved: Awaited<ReturnType<typeof savePrice>>) => {
    setNotice(saved.notice);
    if (!saved.book) return;
    setBook(saved.book);
    window.dispatchEvent(new Event(PRICE_BOOK_CHANGED));
  };
}

export function PriceBookPanel({ saved }: { saved: SavedModelSettings | null | undefined }) {
  const [book, setBook] = useState<PriceBook>({ rules: [], rates: [] });
  const [notice, setNotice] = useState<Notice>({ ok: true, text: '' });
  useEffect(() => {
    invoke<PriceBook>('price_book').then(setBook, (e) => setNotice({ ok: false, text: String(e) }));
  }, []);
  const apply = applySaved(setNotice, setBook);
  const lines = priceBookLines(book);
  return (
    <div data-settings-subsection="price-book" className="mt-5 flex flex-col gap-3 border-t border-line pt-4 text-sm">
      <h3 className="font-semibold text-primary">参考价格与换算</h3>
      <p className="text-xs text-muted">
        由你维护的参考价格，只用于估算，不是服务商账单或实际扣款；订阅月费不分摊到请求。每次保存都追加新版本，旧版本不改写；
        每次调用按发送时刻生效的版本计价，之后改价不重估。
      </p>
      <Lines lines={lines.rules} />
      <RuleEntry saved={saved} apply={apply} />
      <Lines lines={lines.rates} />
      <PriceForm
        fields={RATE_FIELDS}
        initial={RATE_FORM}
        submit="保存汇率"
        onSubmit={(form) => savePrice(invoke, 'save_exchange_rate', rateRequest(form)).then(apply)}
      />
      <p role="status" className={`break-all empty:hidden ${TONE[String(notice.ok)]}`}>
        {notice.text}
      </p>
    </div>
  );
}

function RuleEntry({
  saved,
  apply,
}: {
  saved: SavedModelSettings | null | undefined;
  apply: (saved: Awaited<ReturnType<typeof savePrice>>) => void;
}) {
  const target = priceTarget(saved);
  if (!target) return <p className="text-xs text-muted">请先保存模型服务，再为该服务维护价格规则</p>;
  return (
    <div>
      <p className="mb-2 text-xs text-primary">
        价格作用于已保存服务：{target.settings.label}（服务 #{target.serviceId}
        ）。改名保留同一服务的价格；删除后重建需单独维护。
      </p>
      <PriceForm
        key={target.serviceId}
        fields={RULE_FIELDS}
        initial={{ ...RULE_FORM, modelId: target.settings.modelId }}
        submit="保存价格规则"
        onSubmit={(form) => savePrice(invoke, 'save_price_rule', priceRuleRequest(form, target)).then(apply)}
      />
    </div>
  );
}

function Lines({ lines }: { lines: string[] }) {
  return (
    <ul className="flex flex-col gap-0.5 font-mono text-xs text-muted">
      {lines.map((line) => (
        <li key={line}>{line}</li>
      ))}
    </ul>
  );
}

function PriceForm<F extends Record<string, string>>(props: {
  fields: [keyof F & string, string][];
  initial: F;
  submit: string;
  onSubmit: (form: F) => unknown;
}) {
  const [form, setForm] = useState(props.initial);
  return (
    <form
      className="grid grid-cols-[11rem_1fr] items-center gap-x-2 gap-y-1"
      onSubmit={(event) => {
        event.preventDefault();
        void props.onSubmit(form);
      }}
    >
      {props.fields.map(([key, label]) => (
        <label key={key} className="contents">
          <span className="text-xs text-primary">{label}</span>
          <input
            aria-label={label}
            autoComplete="off"
            spellCheck={false}
            value={form[key]}
            onChange={(event) => setForm({ ...form, [key]: event.target.value })}
            className="rounded-md border border-line bg-base px-2 py-1 font-mono text-xs text-primary outline-none focus:border-brand"
          />
        </label>
      ))}
      <span />
      <Button type="submit" size="sm" className="w-fit">
        {props.submit}
      </Button>
    </form>
  );
}
