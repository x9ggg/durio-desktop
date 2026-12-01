// 模型服务设置（票 69、票 70）：新 Run 此刻会选用的服务、已保存的设置修订与命名凭证状态、服务的使用状态及其变更，
// 以及保存新修订（保存即供之后的新 Run 使用）。
// 判断都在 modelServiceView.ts；凭证输入只随保存交给宿主写入登录钥匙串。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ModelServiceChange, ModelServiceChanged, ModelSettingsView, SaveModelSettings } from '@durio/protocol';
import { PriceBookPanel } from './PriceBookPanel.tsx';
import { Line } from './ToolchainPanel.tsx';
import { followModelSettings, modelServicePanel, type Draft, type ModelSettingsState } from './modelServiceView.ts';

type Shown = ReturnType<typeof modelServicePanel>;

const FIELDS: Array<{ key: keyof Draft; label: string; placeholder: string; type: 'text' | 'password' }> = [
  { key: 'label', label: '服务名称', placeholder: 'OpenDesign', type: 'text' },
  { key: 'baseUrl', label: '地址', placeholder: 'https://…/v1', type: 'text' },
  { key: 'modelId', label: 'model ID', placeholder: '实际发送的模型标识', type: 'text' },
  { key: 'credentialName', label: '凭证引用名', placeholder: 'opendesign', type: 'text' },
  { key: 'credential', label: '凭证', placeholder: '留空则保留钥匙串中已有的凭证', type: 'password' },
];

export function ModelServicePanel({
  panelRef,
  onChanged,
}: {
  panelRef?: React.RefObject<HTMLElement | null>;
  onChanged?: () => void;
} = {}) {
  const [state, setState] = useState<ModelSettingsState>();
  const [error, setError] = useState<string>();
  const onChangedRef = useRef(onChanged);
  onChangedRef.current = onChanged;
  const panel = useMemo(
    () =>
      followModelSettings(
        {
          read: () => invoke<ModelSettingsView>('model_settings'),
          save: (settings, credential) => invoke<SaveModelSettings>('save_model_settings', { settings, credential }),
          change: (change) => invoke<ModelServiceChanged>('change_model_service', { change }),
        },
        (next) => {
          setState(next);
          setError(undefined);
        },
        (e) => setError(`无法读取模型服务设置：${String(e)}`),
        () => onChangedRef.current?.(),
      ),
    [],
  );

  useEffect(() => void panel.refresh(), [panel]);

  const shown = modelServicePanel(state);
  return (
    <section
      ref={panelRef}
      id="model-service-panel"
      aria-label="模型服务"
      tabIndex={-1}
      className="rounded-xl border border-line bg-raised p-5 outline-none focus:ring-2 focus:ring-brand/40"
    >
      <h2 className="mb-3 text-[15px] font-semibold text-primary">模型服务</h2>
      {shown.current ? (
        <Current view={shown.current} onChange={(change) => void panel.change(change)} />
      ) : (
        <p className="text-sm text-muted">正在读取模型服务设置…</p>
      )}
      <p className="mt-2 text-sm text-err empty:hidden">{error}</p>
      <SettingsForm form={shown.form} onEdit={panel.edit} onSave={() => void panel.save()} />
      <PriceBookPanel saved={shown.priceService} />
    </section>
  );
}

function SettingsForm(props: {
  form: Shown['form'];
  onEdit: (field: keyof Draft, value: string) => void;
  onSave: () => void;
}) {
  const { form } = props;
  if (!form) return null;
  return (
    <form
      className="mt-4 flex flex-col gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        props.onSave();
      }}
    >
      {FIELDS.map((field) => (
        <label key={field.key} className="grid grid-cols-[7rem_1fr] items-center gap-2 text-sm">
          <span className="text-primary">{field.label}</span>
          <input
            type={field.type}
            autoComplete="off"
            spellCheck={false}
            value={form.draft[field.key]}
            placeholder={field.placeholder}
            onChange={(event) => props.onEdit(field.key, event.target.value)}
            className="rounded-md border border-line bg-base px-3 py-1.5 font-mono text-sm text-primary outline-none focus:border-brand"
          />
        </label>
      ))}
      <p className="text-xs text-muted">
        凭证由宿主写入登录钥匙串（service {form.keychainService}，账户为凭证引用名），之后不再显示；
        设置只保存地址、model ID 与引用名。保存的修订供之后的新 Run 使用，进行中的 Run
        保持受理时的选择；凭证在每次发送前重读， 轮换后下一次发送即采用新值。
      </p>
      <div className="flex items-center gap-3">
        <button
          type="submit"
          disabled={form.save.disabled}
          className="shrink-0 rounded-md bg-durio px-4 py-1.5 text-sm font-medium text-on-durio disabled:opacity-50"
        >
          {form.save.label}
        </button>
        <p className={`text-sm break-all empty:hidden ${form.notice.className}`}>{form.notice.text}</p>
      </div>
    </form>
  );
}

function Current(props: { view: NonNullable<Shown['current']>; onChange: (change: ModelServiceChange) => void }) {
  const { view } = props;
  return (
    <div className="flex flex-col gap-2">
      <p className="text-xs text-muted">新 Run 此刻会选用</p>
      <Line {...view.active} />
      <p className="mt-1 text-xs text-muted">{view.saved}</p>
      <Line {...view.credential} />
      <ServiceState line={view.service} />
      {view.pending && <p className="text-sm text-active">{view.pending}</p>}
      <ServiceActions actions={view.actions} onChange={props.onChange} />
    </div>
  );
}

/** 服务的使用状态；从未保存设置时没有服务。 */
function ServiceState({ line }: { line: NonNullable<Shown['current']>['service'] }) {
  return line ? <Line {...line} /> : null;
}

/** 此刻可做的使用状态变更（票 70）；没有可做的变更时为空。 */
function ServiceActions(props: {
  actions: NonNullable<Shown['current']>['actions'];
  onChange: (change: ModelServiceChange) => void;
}) {
  return (
    <div className="flex flex-wrap gap-2 empty:hidden">
      {props.actions.map((action) => (
        <button
          key={action.change}
          type="button"
          disabled={action.disabled}
          onClick={() => props.onChange(action.change)}
          className="rounded-md border border-line px-3 py-1 text-sm text-primary disabled:opacity-50"
        >
          {action.label}
        </button>
      ))}
    </div>
  );
}
