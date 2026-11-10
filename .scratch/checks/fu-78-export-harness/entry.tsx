// WebKit 夹具：渲染真实 DiagnosticsExport（App 同款 main 容器与启动诊断面板宽度），
// Tauri invoke 的 export_diagnostics 由测试逐次交回：路径、null（保存面板取消／无路径）或拒绝。
import { createRoot } from 'react-dom/client';
import { DiagnosticsExport } from '../../../apps/desktop/src/App.tsx';
import '../../../apps/desktop/src/styles.css';

type Pending = { resolve: (value: string | null) => void; reject: (error: string) => void };
const w = window as unknown as { __TAURI_INTERNALS__: unknown; __pending?: Pending };
let callback = 0;
w.__TAURI_INTERNALS__ = {
  transformCallback: () => ++callback,
  invoke: (cmd: string) =>
    cmd === 'export_diagnostics'
      ? new Promise((resolve, reject) => {
          w.__pending = { resolve, reject };
        })
      : Promise.resolve(0),
};

createRoot(document.getElementById('root')!).render(
  <main className="mx-auto flex w-full max-w-3xl flex-col gap-6 p-8">
    <section className="rounded-xl border border-line bg-raised p-5">
      <DiagnosticsExport />
    </section>
  </main>,
);
