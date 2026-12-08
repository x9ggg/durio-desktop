// 票 75、票 183：模型服务面板中的参考价格规则与汇率（HITL Q1、Q2 采用 A）。只追加：保存即成为新版本，旧版本保持不变；
// 来源是用户配置，不是服务商账单。保存后通知 Trace 重新读取价格（PRICE_BOOK_CHANGED）。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useState } from 'react';
import type { PriceBook, SavedModelSettings } from '@durio/protocol';
import {
  priceBookRateRows,
  priceBookRuleRows,
  priceRuleRequest,
  priceTarget,
  rateRequest,
  RATE_FORM,
  RULE_FORM,
  savePrice,
  type RateForm,
  type RuleForm,
} from './priceBookView.ts';
import { SettingRow, SettingsSection } from './settings/SettingsSection.tsx';
import { Button, Notice, Table, TextField } from './ui/index.ts';

/** 价格规则或汇率保存后在 window 上派发，Trace 据此重新读取。 */
export const PRICE_BOOK_CHANGED = 'durio:price-book-changed';

const RULE_COLUMNS = [
  { key: 'version', label: '版本', width: '58px' },
  { key: 'service', label: '服务' },
  { key: 'modelProtocol', label: '模型与协议' },
  { key: 'pricing', label: '输入 / 缓存 / 输出（每百万 token）', num: true },
  { key: 'effectiveAt', label: '生效时刻' },
  { key: 'note', label: '依据说明' },
] as const;

const RATE_COLUMNS = [
  { key: 'version', label: '版本', width: '58px' },
  { key: 'pair', label: '换算方向' },
  { key: 'rate', label: '汇率', num: true },
  { key: 'effectiveAt', label: '适用时刻' },
  { key: 'note', label: '来源说明' },
] as const;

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

type PriceNotice = { ok: boolean; text: string };

/** 显示宿主的答复；保存了新版本时换上全部版本，并通知 Trace 重新读取。 */
function applySaved(setNotice: (n: PriceNotice) => void, setBook: (b: PriceBook) => void) {
  return (saved: Awaited<ReturnType<typeof savePrice>>) => {
    setNotice(saved.notice);
    if (!saved.book) return;
    setBook(saved.book);
    window.dispatchEvent(new Event(PRICE_BOOK_CHANGED));
  };
}

export function PriceBookPanel({ saved }: { saved: SavedModelSettings | null | undefined }) {
  const [book, setBook] = useState<PriceBook>({ rules: [], rates: [] });
  const [loadError, setLoadError] = useState<string>();
  const [ruleNotice, setRuleNotice] = useState<PriceNotice>();
  const [rateNotice, setRateNotice] = useState<PriceNotice>();
  useEffect(() => {
    invoke<PriceBook>('price_book').then(
      (next) => {
        setBook(next);
        setLoadError(undefined);
      },
      (e) => setLoadError(String(e)),
    );
  }, []);
  const applyRule = applySaved(setRuleNotice, setBook);
  const applyRate = applySaved(setRateNotice, setBook);
  const ruleRows = priceBookRuleRows(book);
  const rateRows = priceBookRateRows(book);

  return (
    <div data-settings-subsection="price-book">
      {loadError && (
        <div className="mt-4">
          <Notice tone="err">{loadError}</Notice>
        </div>
      )}

      <SettingsSection
        title="参考价格规则"
        description="由你维护的参考价格，只用于估算，不是服务商账单或实际扣款；订阅月费不分摊到请求。每次保存都追加新版本，旧版本不改写；每次调用按发送时刻生效的版本计价，之后改价不重估。"
      >
        {ruleRows.length > 0 ? (
          <div className="du-sset-table-wrap">
            <Table caption="已保存参考价格规则" columns={RULE_COLUMNS} rows={ruleRows} />
          </div>
        ) : (
          <SettingRow title="暂无价格规则" description="还没有价格规则：参考费用显示为未知。" />
        )}
        <RuleEntry saved={saved} apply={applyRule} notice={ruleNotice} />
      </SettingsSection>

      <SettingsSection title="参考汇率换算" description="只追加历史版本；未配置汇率时不做跨币种换算。">
        {rateRows.length > 0 ? (
          <div className="du-sset-table-wrap">
            <Table caption="已保存参考汇率" columns={RATE_COLUMNS} rows={rateRows} />
          </div>
        ) : (
          <SettingRow title="暂无汇率" description="还没有汇率：不做换算。" />
        )}
        <div className="du-sset-body flex flex-col gap-3">
          <PriceForm
            fields={RATE_FIELDS}
            initial={RATE_FORM}
            submit="保存汇率"
            onSubmit={(form) => savePrice(invoke, 'save_exchange_rate', rateRequest(form)).then(applyRate)}
          />
          {rateNotice?.text && <Notice tone={rateNotice.ok ? 'ok' : 'err'}>{rateNotice.text}</Notice>}
        </div>
      </SettingsSection>
    </div>
  );
}

function RuleEntry({
  saved,
  apply,
  notice,
}: {
  saved: SavedModelSettings | null | undefined;
  apply: (saved: Awaited<ReturnType<typeof savePrice>>) => void;
  notice?: PriceNotice;
}) {
  const target = priceTarget(saved);
  if (!target) {
    return (
      <div className="du-sset-body flex flex-col gap-3">
        <Notice tone="info">请先保存模型服务，再为该服务维护价格规则。</Notice>
        {notice?.text && <Notice tone={notice.ok ? 'ok' : 'err'}>{notice.text}</Notice>}
      </div>
    );
  }
  return (
    <div className="du-sset-body flex flex-col gap-3">
      <p className="text-xs text-muted">
        价格作用于已保存服务：<span className="font-medium text-primary">{target.settings.label}</span>（服务 #
        {target.serviceId}）。改名保留同一服务的价格；删除后重建需单独维护。
      </p>
      <PriceForm
        key={target.serviceId}
        fields={RULE_FIELDS}
        initial={{ ...RULE_FORM, modelId: target.settings.modelId }}
        submit="保存价格规则"
        onSubmit={(form) => savePrice(invoke, 'save_price_rule', priceRuleRequest(form, target)).then(apply)}
      />
      {notice?.text && <Notice tone={notice.ok ? 'ok' : 'err'}>{notice.text}</Notice>}
    </div>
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
      className="flex flex-col gap-3"
      onSubmit={(event) => {
        event.preventDefault();
        void props.onSubmit(form);
      }}
    >
      <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
        {props.fields.map(([key, label]) => (
          <TextField
            key={key}
            label={label}
            mono
            value={form[key] ?? ''}
            onChange={(value) => setForm({ ...form, [key]: value })}
          />
        ))}
      </div>
      <Button type="submit" size="sm" className="self-start">
        {props.submit}
      </Button>
    </form>
  );
}
