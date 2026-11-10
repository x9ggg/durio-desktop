// WebKit 布局夹具：渲染真实 ReviewPanel（App 同款 main 容器），Tauri invoke 用合成批次应答。
// 场景复刻 62 原生证据 05／06：config.txt 两个来源标签 + 过时接受；其余文件覆盖其他长状态。
import { createRoot } from 'react-dom/client';
import type { BatchReview, ObjectVersion, ReviewFile } from '@durio/protocol';
import { ReviewPanel } from '../../../apps/desktop/src/ReviewPanel.tsx';
import '../../../apps/desktop/src/styles.css';

const file = (sha: string, size: number): ObjectVersion => ({ kind: 'file', sha256: sha.padEnd(64, '0'), size });
const accepted = (version: ObjectVersion) => ({ version, scope: 'file' as const, acceptedAt: 1 });
const row = (over: Partial<ReviewFile>): ReviewFile => ({
  path: 'x.txt',
  change: { kind: 'modified' },
  baseline: file('ce51d3271d8e', 18),
  result: file('5fc1052c16b7', 54),
  current: { state: 'read', version: file('49be9fa9eec6', 62) },
  currentObjectIdentity: 'id',
  sources: [],
  review: { state: 'pending', superseded: null },
  ...over,
});

const batch: BatchReview = {
  batchId: 'b1',
  runId: '01a1c0b2-1505-777e-ac2b-fad71da02338',
  seq: 1,
  state: 'released',
  openedAt: 1,
  baselineId: '01a1c0b2-2ce0-704e-964b-17be63237246',
  rootPath: '/ws',
  result: { checkpointId: '01a1c0b2-3554-7701-99bf-8f985094e6bc', capturedAt: Date.UTC(2026, 10, 9, 14, 24, 26) },
  restores: [],
  files: [
    row({ path: 'bye.txt', change: { kind: 'created' }, baseline: { kind: 'absent' } }),
    row({
      path: 'config.txt',
      sources: ['attributionUncertain', 'outsideAgentReach'],
      review: { state: 'pending', superseded: accepted(file('5fc1052c16b7', 54)) },
    }),
    row({
      path: 'hello.txt',
      change: { kind: 'created' },
      baseline: { kind: 'absent' },
      sources: ['attributionUncertain'],
      review: { state: 'pending', superseded: accepted(file('5891b5b522d5', 6)) },
    }),
    row({
      path: 'mixed.txt',
      sources: ['includesYourEdits', 'attributionUncertain', 'outsideAgentReach', 'restored'],
      review: { state: 'pending', superseded: accepted(file('5fc1052c16b7', 54)) },
    }),
    row({
      path: 'src/components/very/deep/nested/directory/structure/ReviewPanelLayout.tsx',
      change: { kind: 'renamed', from: 'src/components/very/deep/nested/directory/structure/OldName.tsx' },
      sources: ['includesYourEdits', 'attributionUncertain'],
      review: { state: 'pending', superseded: accepted(file('5fc1052c16b7', 54)) },
    }),
    row({
      path: 'link',
      current: {
        state: 'read',
        version: { kind: 'symlink', target: 'node_modules_pnpm_virtual_store_reviewpanellayoutfixture_0123456789abcdef0123456789abcdef' },
      },
    }),
    row({
      path: 'gone.txt',
      change: { kind: 'unconfirmed', reason: { kind: 'unreadable', detail: 'Permission denied (os error 13)' } },
      sources: ['attributionUncertain', 'outsideAgentReach'],
      result: null,
    }),
    row({
      path: 'ok.txt',
      sources: ['includesYourEdits', 'outsideAgentReach'],
      review: { state: 'accepted', acceptance: accepted(file('49be9fa9eec6', 62)) },
    }),
  ],
};

// 批次头最长状态：写入者仍持有写入归属（无批次结果、批次仍 open）。
const holding: BatchReview = { ...batch, batchId: 'b2', seq: 2, state: 'open', result: null, files: [] };

let callback = 0;
(window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
  transformCallback: () => ++callback,
  invoke: async (cmd: string) => (cmd === 'review_batches' ? [batch, holding] : 0),
};

const root = document.getElementById('root')!;
createRoot(root).render(
  <main className="mx-auto flex w-full max-w-3xl flex-col gap-6 p-8">
    <ReviewPanel
      workspace={{ workspace: { id: 'ws', rootPath: '/ws' } } as never}
    />
  </main>,
);
