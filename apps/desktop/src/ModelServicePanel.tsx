// 模型服务设置（票 69）：本次启动实际选用的服务、已保存的设置修订与命名凭证状态，以及保存新修订。
// 判断都在 modelServiceView.ts；凭证输入只随保存交给宿主写入登录钥匙串。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useState } from 'react';
import type { ModelSettingsView, SaveModelSettings } from '@durio/protocol';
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

export function ModelServicePanel() {
  const [state, setState] = useState<ModelSettingsState>();
  const [error, setError] = useState<string>();
  const panel = useMemo(
    () =>
      followModelSettings(
        {
          read: () => invoke<ModelSettingsView>('model_settings'),
          save: (settings, credential) => invoke<SaveModelSettings>('save_model_settings', { settings, credential }),
        },
        (next) => {
          setState(next);
          setError(undefined);
        },
        (e) => setError(`无法读取模型服务设置：${String(e)}`),
      ),
    [],
  );

  useEffect(() => void panel.refresh(), [panel]);

  const shown = modelServicePanel(state);
  return (
    <section className="rounded-xl border border-line bg-raised p-5">
      <h2 className="mb-3 text-[15px] font-semibold text-primary">模型服务</h2>
      {shown.current ? <Current view={shown.current} /> : <p className="text-sm text-muted">正在读取模型服务设置…</p>}
      <p className="mt-2 text-sm text-err empty:hidden">{error}</p>
      <SettingsForm form={shown.form} onEdit={panel.edit} onSave={() => void panel.save()} />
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
        设置只保存地址、model ID 与引用名。保存的修订在下次启动 durio 时生效。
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

function Current({ view }: { view: NonNullable<Shown['current']> }) {
  return (
    <div className="flex flex-col gap-2">
      <p className="text-xs text-muted">本次启动实际选用</p>
      <Line {...view.active} />
      <p className="mt-1 text-xs text-muted">{view.saved}</p>
      <Line {...view.credential} />
      {view.pending && <p className="text-sm text-active">{view.pending}</p>}
    </div>
  );
}
