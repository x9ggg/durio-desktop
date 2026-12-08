// 模型服务设置（票 69、票 70、票 183）：新 Run 此刻会选用的服务、已保存的设置修订与命名凭证状态、服务的使用状态及其变更，
// 以及保存新修订（保存即供之后的新 Run 使用）。
// 判断都在 modelServiceView.ts；凭证输入只随保存交给宿主写入登录钥匙串。
import { invoke } from '@tauri-apps/api/core';
import { useEffect, useMemo, useRef, useState } from 'react';
import type { ModelServiceChange, ModelServiceChanged, ModelSettingsView, SaveModelSettings } from '@durio/protocol';
import { PriceBookPanel } from './PriceBookPanel.tsx';
import { followModelSettings, modelServicePanel, type Draft, type ModelSettingsState } from './modelServiceView.ts';
import { toneToNoticeTone } from './settings/settingsModel.ts';
import { SettingRow, SettingsSection } from './settings/SettingsSection.tsx';
import { Button, Notice, StatusDot, TextField, TONE_TO_DOT } from './ui/index.ts';
import type { Notice as DomainNotice } from './workspaceView.ts';

type Shown = ReturnType<typeof modelServicePanel>;

const FIELDS: Array<{
  key: keyof Draft;
  label: string;
  placeholder: string;
  type: 'text' | 'secret';
}> = [
  { key: 'label', label: '服务名称', placeholder: 'OpenDesign', type: 'text' },
  { key: 'baseUrl', label: '地址', placeholder: 'https://…/v1', type: 'text' },
  { key: 'modelId', label: 'model ID', placeholder: '实际发送的模型标识', type: 'text' },
  { key: 'credentialName', label: '凭证引用名', placeholder: 'opendesign', type: 'text' },
  { key: 'credential', label: '凭证', placeholder: '留空则保留钥匙串中已有的凭证', type: 'secret' },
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
    <>
      <SettingsSection title="当前模型服务与凭证" sectionRef={panelRef} id="model-service-panel" ariaLabel="模型服务">
        {shown.current ? (
          <Current view={shown.current} onChange={(change) => void panel.change(change)} />
        ) : (
          <SettingRow title="模型服务状态" description="正在读取模型服务设置…" />
        )}
        {error && (
          <div className="du-sset-body">
            <Notice tone="err">{error}</Notice>
          </div>
        )}
      </SettingsSection>
      <SettingsForm form={shown.form} notice={state?.notice} onEdit={panel.edit} onSave={() => void panel.save()} />
      <PriceBookPanel saved={shown.priceService} />
    </>
  );
}

function SettingsForm(props: {
  form: Shown['form'];
  notice: DomainNotice | undefined;
  onEdit: (field: keyof Draft, value: string) => void;
  onSave: () => void;
}) {
  const { form, notice } = props;
  if (!form) return null;

  return (
    <SettingsSection
      title="编辑并保存模型服务配置"
      description={`凭证由宿主写入登录钥匙串（service ${form.keychainService}，账户为凭证引用名），之后不再显示；设置只保存地址、model ID 与引用名。保存的修订供之后的新 Run 使用，进行中的 Run 保持受理时的选择；凭证在每次发送前重读，轮换后下一次发送即采用新值。`}
    >
      <form
        className="du-sset-body flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          props.onSave();
        }}
      >
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          {FIELDS.map((field) => (
            <TextField
              key={field.key}
              label={field.label}
              type={field.type}
              mono
              value={form.draft[field.key]}
              placeholder={field.placeholder}
              onChange={(value) => props.onEdit(field.key, value)}
              className={field.key === 'baseUrl' || field.key === 'credential' ? 'sm:col-span-2' : undefined}
            />
          ))}
        </div>
        <div className="flex flex-wrap items-center gap-3">
          <Button type="submit" variant="primary" size="sm" disabled={form.save.disabled}>
            {form.save.label}
          </Button>
        </div>
        {notice && <Notice tone={toneToNoticeTone(notice.tone)}>{notice.text}</Notice>}
      </form>
    </SettingsSection>
  );
}

function Current(props: { view: NonNullable<Shown['current']>; onChange: (change: ModelServiceChange) => void }) {
  const { view } = props;
  return (
    <>
      <SettingRow title="新 Run 此刻会选用" description={view.active.detail}>
        <StatusDot state={TONE_TO_DOT[view.active.tone]} label={view.active.label} />
      </SettingRow>
      <SettingRow title={view.saved} description={view.credential.detail}>
        <StatusDot state={TONE_TO_DOT[view.credential.tone]} label={view.credential.label} />
      </SettingRow>
      {view.service && (
        <SettingRow title="服务使用状态" description={view.service.detail}>
          <StatusDot state={TONE_TO_DOT[view.service.tone]} label={view.service.label} />
        </SettingRow>
      )}
      {view.pending && (
        <div className="du-sset-body">
          <Notice tone="warn">{view.pending}</Notice>
        </div>
      )}
      {view.actions.length > 0 && (
        <SettingRow title="服务控制操作" description="停用仅阻止新发送；撤销授权会停止相关 Run。">
          {view.actions.map((action) => (
            <Button
              key={action.change}
              size="sm"
              variant={action.change === 'delete' ? 'danger' : 'default'}
              disabled={action.disabled}
              onClick={() => props.onChange(action.change)}
            >
              {action.label}
            </Button>
          ))}
        </SettingRow>
      )}
    </>
  );
}
