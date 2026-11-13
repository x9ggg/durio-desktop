// Real RunsPanel and app CSS; only the host and editor boundary use synthetic responses.
import { createRoot } from 'react-dom/client';
import { RunsPanel } from '../../../apps/desktop/src/RunsPanel.tsx';
import '../../../apps/desktop/src/styles.css';

const run = {
  id: 'r1', taskId: 't1', sessionId: 's1', turnId: 'u1', turnSeq: 1,
  workspaceId: 'ws', workspaceRoot: '/ws',
  input: '请检查工作台的文件编辑、任务续作和执行记录，并整理这些功能在窄窗口中的布局表现。'.repeat(3),
  status: { state: 'completed' }, output: null, traceGap: null,
  acceptedAt: 1, endedAt: 2, modelRequestCount: 0, pause: null,
  stopRequest: null, unsettledProcesses: 0, reconciledAt: null, lastAttemptUnreachable: false,
};
window.submissions = [];
let callback = 0;
window.__TAURI_INTERNALS__ = {
  transformCallback: () => ++callback,
  invoke: async (cmd, args) => {
    switch (cmd) {
      case 'plugin:event|listen': return ++callback;
      case 'plugin:event|unlisten': return null;
      // Deliberately keep the accepted Run out of list_runs (#84's refresh window).
      case 'list_runs': return [run];
      case 'run_readiness': return { blocked: null, isolation: { state: 'passed' }, modelService: {
        label: '布局夹具', modelId: 'synthetic', protocol: 'responses', credentialSource: 'none',
      } };
      case 'workspace_rules': return { version: 0, rules: [] };
      case 'price_book': return { rules: [], rates: [] };
      case 'run_detail': return null;
      case 'start_run':
        window.submissions.push(args.submission);
        return { kind: 'accepted', replayed: false, run: { ...run, id: 'accepted-run', taskId: 'accepted-task' } };
      default: throw new Error(`Unexpected host call: ${cmd}`);
    }
  },
};

createRoot(document.getElementById('root')).render(
  <main className="mx-auto flex w-full max-w-3xl flex-col gap-6 p-8">
    <RunsPanel
      workspace={{ workspace: { id: 'ws', projectId: 'project', rootPath: '/ws', registeredAt: 1 }, directory: { state: 'available', empty: false } }}
      buffers={{ state: { tabs: [], opening: false }, editor: { send: (send) => send(undefined) }, binding: { selection: () => undefined } }}
      next={{ attachments: [], attach: () => {}, remove: () => {}, clear: () => {} }}
      onRefused={() => { throw new Error('Unexpected refusal'); }}
    />
  </main>,
);
