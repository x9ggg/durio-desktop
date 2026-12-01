// 票 155 Seam ③：全局指令面板纯视图与状态归约测试。
import assert from 'node:assert/strict';
import test from 'node:test';
import type { GlobalInstructionsView } from '@durio/protocol';
import {
  buildSaveGlobalInstructionsRequest,
  estimateTokensFromBytes,
  INSTRUCTION_BYTE_LIMIT,
  initialGlobalInstructionsState,
  projectGlobalInstructions,
  reduceGlobalInstructions,
  utf8Bytes,
} from './globalInstructionsView.ts';

function sampleView(overrides: Partial<GlobalInstructionsView> = {}): GlobalInstructionsView {
  const content = overrides.content ?? '';
  const bytes = overrides.bytes ?? utf8Bytes(content);
  return {
    content,
    enabled: true,
    updatedAt: null,
    bytes,
    maxBytes: INSTRUCTION_BYTE_LIMIT,
    estimatedTokens: estimateTokensFromBytes(bytes),
    containsKnownSecret: false,
    secretWarning: null,
    ...overrides,
  };
}

test('utf8Bytes and estimateTokensFromBytes match host ceiling-by-4 semantics', () => {
  assert.equal(utf8Bytes('abc'), 3);
  assert.equal(utf8Bytes('中文'), 6);
  assert.equal(estimateTokensFromBytes(0), 0);
  assert.equal(estimateTokensFromBytes(1), 1);
  assert.equal(estimateTokensFromBytes(4), 1);
  assert.equal(estimateTokensFromBytes(5), 2);
  assert.equal(estimateTokensFromBytes(32768), 8192);
});

test('global instructions reducer tracks edits, enforces 32 KiB limit, and handles secret refusal', () => {
  let state = initialGlobalInstructionsState();
  state = reduceGlobalInstructions(state, {
    type: 'finishLoad',
    view: sampleView({ content: '默认指令', enabled: true, updatedAt: 1700000000000 }),
  });

  const clean = projectGlobalInstructions(state);
  assert.equal(clean.ready, true);
  assert.equal(clean.dirty, false);
  assert.equal(clean.canSave, false);
  assert.match(clean.budgetLine, /12 \/ 32,768 字节 · 约 ≈ 3 tokens（预览估算）/);

  // 编辑超出 32 KiB 上限时禁用保存并标记超限。
  state = reduceGlobalInstructions(state, {
    type: 'editContent',
    content: 'a'.repeat(INSTRUCTION_BYTE_LIMIT + 1),
  });
  const oversized = projectGlobalInstructions(state);
  assert.equal(oversized.dirty, true);
  assert.equal(oversized.overLimit, true);
  assert.equal(oversized.canSave, false);

  // 编辑合法正文并保存命中已知秘密拒绝时，保留草稿并展示明确错误。
  state = reduceGlobalInstructions(state, { type: 'editContent', content: 'token=sk-secret' });
  assert.deepEqual(buildSaveGlobalInstructionsRequest(state), {
    content: 'token=sk-secret',
    enabled: true,
  });
  state = reduceGlobalInstructions(state, { type: 'beginSave' });
  state = reduceGlobalInstructions(state, {
    type: 'finishSave',
    outcome: {
      outcome: 'refused',
      reason: { kind: 'containsKnownSecret', detail: '全局指令正文包含宿主当前已知的秘密，已拒绝保存' },
    },
  });
  assert.equal(state.saving, false);
  assert.equal(state.draftContent, 'token=sk-secret');
  assert.equal(state.notice?.tone, 'err');
  assert.match(state.notice?.text ?? '', /已知的秘密/);

  // 还原草稿回到已保存版本。
  state = reduceGlobalInstructions(state, { type: 'resetDraft' });
  assert.equal(state.draftContent, '默认指令');
});

test('global instructions projection surfaces late-secret warning banner without mutating draft', () => {
  let state = initialGlobalInstructionsState();
  state = reduceGlobalInstructions(state, {
    type: 'finishLoad',
    view: sampleView({
      content: 'old text with rotated credential',
      enabled: true,
      containsKnownSecret: true,
      secretWarning: '已保存的全局指令命中当前已知的秘密：发送新 Turn 时将拒绝注入并记为缺失，完整备份也会被拒绝',
    }),
  });
  const view = projectGlobalInstructions(state);
  assert.ok(view.secretWarning);
  assert.match(view.secretWarning, /拒绝注入/);
  assert.match(view.statusLine, /不会注入/);
});

test('background recheck after model service change surfaces secret warning without clobbering dirty draft', () => {
  let state = initialGlobalInstructionsState();
  state = reduceGlobalInstructions(state, {
    type: 'finishLoad',
    view: sampleView({ content: 'saved with sk-rotated', enabled: true }),
  });

  // 用户正在编辑未保存草稿。
  state = reduceGlobalInstructions(state, { type: 'editContent', content: 'unsaved local edit' });
  state = reduceGlobalInstructions(state, { type: 'toggleEnabled', enabled: false });

  // 凭证登记触发后台重新核对：不闪烁 loading，保留未保存草稿，同时立刻呈现秘密告警。
  state = reduceGlobalInstructions(state, { type: 'beginLoad', background: true });
  assert.equal(state.loading, false);
  state = reduceGlobalInstructions(state, {
    type: 'finishLoad',
    preserveDirty: true,
    view: sampleView({
      content: 'saved with sk-rotated',
      enabled: true,
      containsKnownSecret: true,
      secretWarning: '已保存的全局指令命中当前已知的秘密',
    }),
  });
  assert.equal(state.draftContent, 'unsaved local edit');
  assert.equal(state.draftEnabled, false);
  const proj = projectGlobalInstructions(state);
  assert.equal(proj.dirty, true);
  assert.match(proj.secretWarning ?? '', /已知的秘密/);

  // 干净态下后台重新核对则同步更新草稿。
  state = reduceGlobalInstructions(state, { type: 'resetDraft' });
  state = reduceGlobalInstructions(state, {
    type: 'finishLoad',
    preserveDirty: true,
    view: sampleView({ content: 'clean refreshed', enabled: false }),
  });
  assert.equal(state.draftContent, 'clean refreshed');
  assert.equal(state.draftEnabled, false);
});
