import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  ActiveModel,
  ModelServiceView,
  ModelSettings,
  ModelSettingsView,
  NotSavedReason,
  SaveModelSettings,
} from '@durio/protocol';
import {
  activeLine,
  credentialLine,
  followModelSettings,
  modelServicePanel,
  notSavedText,
  pendingText,
  type ModelSettingsState,
} from './modelServiceView.ts';

const settings: ModelSettings = {
  label: 'OpenDesign',
  baseUrl: 'https://api.example.test/v1',
  modelId: 'model-a',
  credentialName: 'opendesign',
};
const service = (credentialSource: string): ModelServiceView => ({
  label: 'OpenDesign',
  modelId: 'model-a',
  protocol: 'openai-responses',
  baseUrl: 'https://api.example.test/v1',
  credentialSource,
});
const fromSettings = (revision: number): ActiveModel => ({
  kind: 'ready',
  source: { kind: 'settings', revision },
  service: service(`登录钥匙串 opendesign（设置修订 ${revision}）`),
});
const view = (revision: number | null, active: ActiveModel): ModelSettingsView => ({
  saved: revision === null ? null : { revision, savedAt: 1, settings },
  credential: revision === null ? { state: 'notConfigured' } : { state: 'available' },
  active,
  keychainService: 'app.durio.desktop.dev.model-service',
});

// ---- 展示规则 ----

test('the credential line names the reference and keeps the keychain status code', () => {
  assert.deepEqual(credentialLine({ state: 'available' }, 'opendesign'), {
    tone: 'ok',
    label: '可用',
    detail: '登录钥匙串中有命名凭证「opendesign」；值不显示。',
  });
  assert.equal(credentialLine({ state: 'notConfigured' }, '').tone, 'active');
  const problems = [
    { kind: 'missing' },
    { kind: 'denied', code: -128 },
    { kind: 'unavailable', code: -25308 },
    { kind: 'failed', code: -50 },
    { kind: 'notText' },
  ] as const;
  const lines = problems.map((problem) => credentialLine({ state: 'problem', problem }, 'opendesign'));
  assert.deepEqual(
    lines.map((l) => l.label),
    ['缺失', '被拒绝', '钥匙串不可用', '读取失败', '不是文本'],
  );
  assert.ok(lines.every((l) => l.tone === 'err'));
  assert.match(lines[0]!.detail, /「opendesign」/);
  assert.match(lines[1]!.detail, /OSStatus -128/);
  assert.match(lines[2]!.detail, /OSStatus -25308/);
  assert.match(lines[3]!.detail, /OSStatus -50/);
});

test('the active line says which source this launch uses, and why it cannot be used', () => {
  assert.deepEqual(activeLine({ kind: 'notConfigured' }), {
    tone: 'active',
    label: '未配置',
    detail: '本次启动没有模型服务；保存设置后重启 durio 生效。',
  });
  assert.deepEqual(activeLine(fromSettings(2)), {
    tone: 'ok',
    label: '设置修订 2',
    detail: 'OpenDesign · model-a · https://api.example.test/v1（凭证：登录钥匙串 opendesign（设置修订 2））',
  });
  const env = activeLine({ kind: 'ready', source: { kind: 'environment' }, service: service('环境变量 K') });
  assert.equal(env.label, '开发接缝');
  assert.match(env.detail, /DURIO_MODEL_\*.*环境变量 K/);
  assert.deepEqual(
    activeLine({
      kind: 'unusable',
      source: { kind: 'settings', revision: 3 },
      reason: '登录钥匙串不可用（OSStatus -25308）',
    }),
    { tone: 'err', label: '设置修订 3 不可用', detail: '登录钥匙串不可用（OSStatus -25308）' },
  );
  assert.equal(activeLine({ kind: 'unusable', source: { kind: 'environment' }, reason: 'r' }).label, '开发接缝不可用');
});

test('a saved revision that this launch does not use says when it takes effect', () => {
  assert.equal(pendingText(view(null, { kind: 'notConfigured' })), undefined);
  assert.equal(pendingText(view(2, fromSettings(2))), undefined);
  assert.equal(pendingText(view(3, fromSettings(2))), '已保存设置修订 3，重启 durio 后生效。');
  assert.equal(pendingText(view(1, { kind: 'notConfigured' })), '已保存设置修订 1，重启 durio 后生效。');
  assert.equal(
    pendingText(view(1, { kind: 'ready', source: { kind: 'environment' }, service: service('环境变量 K') })),
    '本次启动使用开发接缝（DURIO_MODEL_* 环境变量）；设置修订 1 在不设置这些变量的启动中使用。',
  );
});

test('each refusal says what to fix and never claims the keychain changed when it did not', () => {
  const reasons: NotSavedReason[] = [
    { kind: 'invalid', field: 'baseUrl', detail: '只接受 https 地址' },
    { kind: 'carriesCredential', field: 'modelId' },
    { kind: 'keychain', problem: { kind: 'denied', code: -61 } },
    { kind: 'store', detail: 'disk full', credentialWritten: true },
    { kind: 'store', detail: 'disk full', credentialWritten: false },
  ];
  const texts = reasons.map(notSavedText);
  assert.equal(texts[0], '地址：只接受 https 地址');
  assert.match(texts[1]!, /^model ID 含有凭证值/);
  assert.match(texts[2]!, /写入登录钥匙串.*OSStatus -61/);
  assert.match(texts[3]!, /disk full.*钥匙串中的凭证已写入/);
  assert.ok(!texts[4]!.includes('已写入'), texts[4]);
});

test('until the settings are read the panel shows neither the current settings nor the form', () => {
  assert.deepEqual(modelServicePanel(undefined), { current: undefined, form: undefined });
  const draft = { ...settings, credential: '' };
  assert.deepEqual(modelServicePanel({ view: undefined, draft, busy: false }), { current: undefined, form: undefined });
});

test('the read settings show what this launch uses, the saved revision with its credential, and when it applies', () => {
  const draft = { ...settings, credential: 'secret' };
  const saved = view(3, fromSettings(2));
  const shown = modelServicePanel({ view: saved, draft, busy: false });
  assert.deepEqual(shown.current, {
    active: activeLine(saved.active),
    saved: `已保存设置修订 3（${new Date(1).toLocaleString('zh-CN')}）的命名凭证`,
    credential: { tone: 'ok', label: '可用', detail: '登录钥匙串中有命名凭证「opendesign」；值不显示。' },
    pending: '已保存设置修订 3，重启 durio 后生效。',
  });

  const never = modelServicePanel({
    view: { ...view(null, { kind: 'notConfigured' }), credential: { state: 'problem', problem: { kind: 'missing' } } },
    draft,
    busy: false,
  });
  assert.equal(never.current?.saved, '已保存的设置');
  assert.deepEqual(never.current?.credential, credentialLine({ state: 'problem', problem: { kind: 'missing' } }, ''));
  assert.equal(never.current?.pending, undefined);
});

test('the form keeps the draft, names the keychain service, disables saving while busy and shows the latest notice', () => {
  const draft = { ...settings, credential: 'secret' };
  const saved = view(2, fromSettings(2));
  assert.deepEqual(modelServicePanel({ view: saved, draft, busy: false }).form, {
    draft,
    keychainService: 'app.durio.desktop.dev.model-service',
    save: { label: '保存设置', disabled: false },
    notice: { text: '', className: 'text-ok' },
  });
  const busy = modelServicePanel({ view: saved, draft, busy: true, notice: { tone: 'err', text: '没有保存：x' } });
  assert.deepEqual(busy.form?.save, { label: '请稍候…', disabled: true });
  assert.deepEqual(busy.form?.notice, { text: '没有保存：x', className: 'text-err' });
});

// ---- 读取、编辑与保存 ----

function fixture() {
  const reads: Array<(v: ModelSettingsView) => void> = [];
  const saves: Array<{ settings: ModelSettings; credential: string | null; resolve: (o: SaveModelSettings) => void }> =
    [];
  const states: ModelSettingsState[] = [];
  const panel = followModelSettings(
    {
      read: () => new Promise((resolve) => reads.push(resolve)),
      save: (settings, credential) => new Promise((resolve) => saves.push({ settings, credential, resolve })),
    },
    (s) => states.push(s),
    () => {},
  );
  const last = () => {
    assert.ok(states.length > 0, 'the panel rendered');
    return states.at(-1)!;
  };
  /** 第 i 次读取以 v 完成；先确认宿主确实被读取过。 */
  const read = (i: number, v: ModelSettingsView) => {
    assert.ok(reads[i], `the host was read ${i + 1} time(s)`);
    reads[i](v);
  };
  /** 第 i 次保存的请求；先确认宿主确实收到了保存。 */
  const saved = (i: number) => {
    assert.ok(saves[i], `the host was asked to save ${i + 1} time(s)`);
    return saves[i];
  };
  return { panel, reads, saves, last, read, saved };
}

test('the form starts from the saved revision, or from defaults when nothing is saved', async () => {
  const empty = fixture();
  const loaded = empty.panel.refresh();
  assert.equal(empty.reads.length, 1, 'the host was asked');
  empty.read(0, view(null, { kind: 'notConfigured' }));
  await loaded;
  assert.deepEqual(empty.last().draft, {
    label: 'OpenDesign',
    baseUrl: '',
    modelId: '',
    credentialName: 'opendesign',
    credential: '',
  });

  const saved = fixture();
  const read = saved.panel.refresh();
  saved.read(0, view(2, fromSettings(2)));
  await read;
  assert.deepEqual(saved.last().draft, { ...settings, credential: '' });
  assert.equal(saved.last().view?.saved?.revision, 2);
});

test('saving sends the form, leaves an empty credential out, and clears the credential once saved', async () => {
  const f = fixture();
  const read = f.panel.refresh();
  f.read(0, view(1, fromSettings(1)));
  await read;
  f.panel.edit('modelId', 'model-b');

  const unchanged = f.panel.save();
  assert.equal(f.saves.length, 1);
  assert.deepEqual(f.saved(0).settings, { ...settings, modelId: 'model-b' });
  assert.equal(f.saved(0).credential, null, 'an empty credential keeps the one in the keychain');
  f.saved(0).resolve({ outcome: 'saved', view: view(2, fromSettings(1)) });
  await unchanged;
  assert.deepEqual(f.last().notice, { tone: 'ok', text: '已保存设置修订 2，重启 durio 后生效。' });

  f.panel.edit('credential', 'sk-synthetic-ui');
  const rotated = f.panel.save();
  assert.equal(f.saved(1).credential, 'sk-synthetic-ui');
  assert.equal(f.last().busy, true);
  f.panel.save();
  assert.equal(f.saves.length, 2, 'no second save while one is in progress');
  f.saved(1).resolve({ outcome: 'saved', view: view(3, fromSettings(1)) });
  await rotated;
  assert.equal(f.last().draft.credential, '', 'the credential is not kept in the form');
  assert.equal(f.last().view?.saved?.revision, 3);
  assert.equal(f.last().busy, false);
});

test('a refused save keeps the form and the shown settings and says why', async () => {
  const f = fixture();
  const read = f.panel.refresh();
  f.read(0, view(1, fromSettings(1)));
  await read;
  f.panel.edit('baseUrl', 'http://api.example.test/v1');

  const saving = f.panel.save();
  f.saved(0).resolve({
    outcome: 'notSaved',
    reason: { kind: 'invalid', field: 'baseUrl', detail: '只接受 https 地址' },
  });
  await saving;

  assert.equal(f.last().draft.baseUrl, 'http://api.example.test/v1');
  assert.equal(f.last().view?.saved?.revision, 1);
  assert.deepEqual(f.last().notice, { tone: 'err', text: '没有保存：地址：只接受 https 地址' });
  assert.equal(f.last().busy, false, 'the corrected form can be saved again');
});

test('a failing host call is reported and the panel can save again', async () => {
  const states: ModelSettingsState[] = [];
  const panel = followModelSettings(
    {
      read: () => Promise.resolve(view(1, fromSettings(1))),
      save: () => Promise.reject(new Error('ipc down')),
    },
    (s) => states.push(s),
    () => {},
  );
  await panel.refresh();

  await panel.save();

  assert.ok(states.length > 0, 'the panel rendered');
  assert.deepEqual(states.at(-1)!.notice, { tone: 'err', text: '无法保存模型服务设置：Error: ipc down' });
  assert.equal(states.at(-1)!.busy, false);
});
