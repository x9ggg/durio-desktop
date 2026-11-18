import { useState } from 'react';
import { gitCommitView, messageAfterCommit, type CommitInput } from './gitCommitView.ts';
import type { GitPanelControls } from './GitPanelControls.tsx';
import { LITERAL } from './literalInput.ts';

const BUTTON = 'rounded-md border border-line px-2 py-1 text-xs disabled:opacity-40';

export function GitCommitBox(
  props: Omit<CommitInput, 'message' | 'working'> & {
    panel: GitPanelControls;
  },
) {
  const [message, setMessage] = useState<string>();
  const view = gitCommitView({ ...props, message, working: props.panel.state.working });
  return (
    <section hidden={view.hidden} aria-label="提交已暂存改动" className="mt-3 flex flex-col gap-2 text-xs">
      <h3 className="font-medium break-all text-primary">提交 · {view.workspaceRoot}</h3>
      <p className="text-muted">将提交的文件</p>
      <CommitFiles files={view.files} />
      <p className="text-muted">{view.note}</p>
      <p role="status" className="text-warn empty:hidden">
        {view.pending}
      </p>
      <p hidden={view.noUnsaved} className="text-muted">
        未保存的缓冲
      </p>
      <CommitFiles files={view.unsaved} />
      <label htmlFor="git-commit-message" className="text-muted">
        提交信息（必填）
      </label>
      <textarea
        id="git-commit-message"
        {...LITERAL}
        required
        rows={4}
        value={view.message}
        disabled={props.panel.state.working}
        onChange={(event) => setMessage(event.target.value)}
        className="rounded-md border border-line bg-base p-2 text-sm text-primary"
      />
      <p role="status" className="text-muted empty:hidden">
        {view.reason}
      </p>
      <button
        type="button"
        className={`${BUTTON} self-start`}
        disabled={view.disabled}
        onClick={() =>
          void props.panel.control
            .request(view.action)
            .then((record) => setMessage(messageAfterCommit(record, message)))
        }
      >
        提交已暂存改动
      </button>
    </section>
  );
}

function CommitFiles({ files }: { files: string[] }) {
  return (
    <ul className="list-inside list-disc break-all text-body">
      {files.map((file) => (
        <li key={file}>{file}</li>
      ))}
    </ul>
  );
}
