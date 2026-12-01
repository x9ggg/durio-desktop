import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type {
  ActiveModel,
  ModelServiceChange,
  ModelServiceChanged,
  ModelServiceState,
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
  serviceActions,
  serviceLine,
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
const view = (
  revision: number | null,
  active: ActiveModel,
  state: ModelServiceState = 'enabled',
): ModelSettingsView => ({
  saved: revision === null ? null : { revision, savedAt: 1, settings, serviceId: 1, state },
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
    detail: '没有可用的模型服务；保存设置后新 Run 即可使用。',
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

// 票 70：保存的修订立即供新 Run 使用，不再有「重启后生效」；只说明开发接缝与已删除服务的情形。
test('a saved revision applies to new runs at once; only the development seam or a deleted service is explained', () => {
  assert.equal(pendingText(view(null, { kind: 'notConfigured' })), undefined);
  assert.equal(pendingText(view(2, fromSettings(2))), undefined);
  assert.equal(
    pendingText(view(1, { kind: 'notConfigured' }, 'deleted')),
    '设置修订 1 所属的服务已删除；保存新的设置会建立另一个服务，已删除服务的旧 Run 不会恢复发送。',
  );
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
  assert.deepEqual(modelServicePanel(undefined), { current: undefined, form: undefined, priceService: undefined });
  const draft = { ...settings, credential: '' };
  assert.deepEqual(modelServicePanel({ view: undefined, draft, busy: false }), {
    current: undefined,
    form: undefined,
    priceService: undefined,
  });
});

test('the read settings show what this launch uses, the saved revision with its credential, and when it applies', () => {
  const draft = { ...settings, credential: 'secret' };
  const saved = view(3, fromSettings(2));
  const shown = modelServicePanel({ view: saved, draft, busy: false });
  assert.equal(shown.priceService, saved.saved, 'price entry receives the exact saved identity');
  assert.deepEqual(shown.current, {
    active: activeLine(saved.active),
    saved: `已保存设置修订 3（${new Date(1).toLocaleString('zh-CN')}）的命名凭证`,
    credential: { tone: 'ok', label: '可用', detail: '登录钥匙串中有命名凭证「opendesign」；值不显示。' },
    pending: undefined,
    service: serviceLine('enabled'),
    actions: serviceActions('enabled', false),
  });

  const never = modelServicePanel({
    view: { ...view(null, { kind: 'notConfigured' }), credential: { state: 'problem', problem: { kind: 'missing' } } },
    draft,
    busy: false,
  });
  assert.equal(never.current?.saved, '已保存的设置');
  assert.deepEqual(never.current?.credential, credentialLine({ state: 'problem', problem: { kind: 'missing' } }, ''));
  assert.equal(never.current?.pending, undefined);
  assert.equal(never.current?.service, undefined);
  assert.deepEqual(never.current?.actions, []);
});

// 票 70：服务的使用状态与可做的变更。
test('the service line says what each state blocks, and only the changes that apply are offered', () => {
  assert.deepEqual(serviceLine('enabled'), {
    tone: 'ok',
    label: '启用',
    detail: '新 Run 与进行中 Run 的后续模型调用照常发送；每次发送前重读凭证。',
  });
  const disabled = serviceLine('disabled');
  assert.equal(disabled.label, '已停用');
  assert.match(disabled.detail, /进行中 Run 的后续调用与重试/);
  assert.match(disabled.detail, /不被停止/);
  const revoked = serviceLine('revoked');
  assert.equal(revoked.tone, 'err');
  assert.match(revoked.detail, /已被请求停止/);
  assert.match(revoked.detail, /不代表服务商已撤销凭证/);
  const deleted = serviceLine('deleted');
  assert.match(deleted.detail, /历史保留/);
  assert.match(deleted.detail, /钥匙串中的凭证没有删除/);

  const offered = (state: ModelServiceState) => serviceActions(state, false).map((a) => a.change);
  assert.deepEqual(offered('enabled'), ['disable', 'revoke', 'delete']);
  assert.deepEqual(offered('disabled'), ['enable', 'revoke', 'delete']);
  assert.deepEqual(offered('revoked'), ['enable', 'delete']);
  assert.deepEqual(offered('deleted'), []);
  assert.deepEqual(
    serviceActions('enabled', false).map((a) => a.label),
    ['停用', '撤销授权并停止相关 Run', '删除配置'],
  );
  assert.ok(serviceActions('disabled', true).every((a) => a.disabled));
  assert.ok(serviceActions('disabled', false).every((a) => !a.disabled));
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
  const changes: Array<{
    change: ModelServiceChange;
    resolve: (o: ModelServiceChanged) => void;
    reject: (e: unknown) => void;
  }> = [];
  const states: ModelSettingsState[] = [];
  const panel = followModelSettings(
    {
      read: () => new Promise((resolve) => reads.push(resolve)),
      save: (settings, credential) => new Promise((resolve) => saves.push({ settings, credential, resolve })),
      change: (change) => new Promise((resolve, reject) => changes.push({ change, resolve, reject })),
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
  return { panel, reads, saves, changes, last, read, saved };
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
  assert.deepEqual(f.last().notice, {
    tone: 'ok',
    text: '已保存设置修订 2：之后的新 Run 使用它，进行中的 Run 保持受理时的选择。',
  });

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
      change: () => Promise.reject(new Error('ipc down')),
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

// 票 70：停用、启用、撤权与删除由宿主生效；面板显示宿主交回的设置、受影响的进行中 Run，以及没有生效的原因。
test('a service change shows the state the host reports and the running runs it affects', async () => {
  const f = fixture();
  const read = f.panel.refresh();
  f.read(0, view(1, fromSettings(1)));
  await read;

  const disabling = f.panel.change('disable');
  assert.equal(f.changes[0]?.change, 'disable');
  assert.equal(f.last().busy, true);
  f.panel.change('revoke');
  assert.equal(f.changes.length, 1, 'no second change while one is in progress');
  f.changes[0]!.resolve({ view: view(1, { kind: 'notConfigured' }, 'disabled'), affectedRuns: ['r1', 'r2'] });
  await disabling;
  assert.equal(f.last().view?.saved?.state, 'disabled');
  assert.equal(f.last().busy, false);
  assert.deepEqual(f.last().notice, {
    tone: 'ok',
    text: '已停用：2 个进行中的 Run 之后的模型调用不会发送（它们没有被停止）。',
  });

  const texts: Array<[ModelServiceChange, string[], string]> = [
    ['enable', [], '已启用：新 Run 与进行中 Run 的后续调用照常发送。'],
    ['revoke', ['r1'], '已撤销使用授权：已请求停止 1 个依赖它的进行中 Run。'],
    ['delete', [], '已删除配置：修订与 Trace 历史保留，钥匙串中的凭证没有删除。'],
    ['disable', [], '已停用：没有进行中的 Run 受影响。'],
  ];
  for (const [i, [change, affectedRuns, text]] of texts.entries()) {
    const changing = f.panel.change(change);
    f.changes[i + 1]!.resolve({ view: view(1, { kind: 'notConfigured' }), affectedRuns });
    await changing;
    assert.deepEqual(f.last().notice, { tone: 'ok', text }, change);
  }

  const refused = f.panel.change('enable');
  f.changes[5]!.reject('模型服务已删除，不能再变更');
  await refused;
  assert.deepEqual(f.last().notice, { tone: 'err', text: '没有变更：模型服务已删除，不能再变更' });
  assert.equal(f.last().busy, false);
});

test('票 155: followModelSettings notifies onChanged only when save or service change succeeds', async () => {
  let notifications = 0;
  let saveOutcome: SaveModelSettings = {
    outcome: 'notSaved',
    reason: { kind: 'invalid', field: 'modelId', detail: '不能为空' },
  };
  const panel = followModelSettings(
    {
      read: async () => view(1, fromSettings(1)),
      save: async () => saveOutcome,
      change: async () => ({ view: view(1, { kind: 'notConfigured' }, 'disabled'), affectedRuns: [] }),
    },
    () => {},
    () => {},
    () => {
      notifications += 1;
    },
  );
  await panel.refresh();
  assert.equal(notifications, 0);

  await panel.save();
  assert.equal(notifications, 0, 'refused save must not notify');

  saveOutcome = { outcome: 'saved', view: view(2, fromSettings(2)) };
  await panel.save();
  assert.equal(notifications, 1, 'successful save notifies listeners to re-check global instructions');

  await panel.change('disable');
  assert.equal(notifications, 2, 'service state change notifies listeners');
});
