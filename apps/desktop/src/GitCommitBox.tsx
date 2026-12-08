import { useEffect, useRef, useState } from 'react';
import { afterCommit, gitCommitView, type CommitInput } from './gitCommitView.ts';
import type { GitPanelControls } from './GitPanelControls.tsx';
import { LITERAL } from './literalInput.ts';
import { Button, SelectChip, Tag } from './ui/index.ts';

export function GitCommitBox(
  props: Omit<CommitInput, 'message' | 'working'> & {
    panel: GitPanelControls;
    focusSeq?: number;
  },
) {
  const [message, setMessage] = useState<string>();
  const sectionRef = useRef<HTMLElement>(null);
  const textareaRef = useRef<HTMLTextAreaElement>(null);
  const handledFocusSeqRef = useRef(0);
  const view = gitCommitView({ ...props, message, working: props.panel.state.working });
  const focusSeq = props.focusSeq ?? 0;

  useEffect(() => {
    if (!focusSeq || view.hidden || handledFocusSeqRef.current === focusSeq) return;
    handledFocusSeqRef.current = focusSeq;
    const target = textareaRef.current && !textareaRef.current.disabled ? textareaRef.current : sectionRef.current;
    target?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    target?.focus();
  }, [focusSeq, view.hidden]);

  const upstream =
    props.git.status?.state === 'ready' && props.git.workspaceId === props.workspaceId
      ? props.git.status.repository.upstream
      : null;

  return (
    <section
      ref={sectionRef}
      tabIndex={-1}
      hidden={view.hidden}
      aria-label="提交已暂存改动"
      className="du-rpanel-card du-commit text-xs outline-none focus:ring-2 focus:ring-brand/40"
    >
      <div className="du-commit-h">
        <SelectChip
          icon="branch"
          value={view.branch ?? view.scopeLabel}
          disabled
          aria-label={`当前分支 ${view.branch ?? view.scopeLabel ?? ''}`}
        />
        {upstream && (
          <span className="du-commit-ab">
            ↑{upstream.ahead} ↓{upstream.behind}
          </span>
        )}
      </div>
      {view.files.length > 0 && (
        <div className="flex flex-col gap-1 min-w-0">
          <p className="text-muted">将提交的文件（{view.files.length}）</p>
          <CommitFiles files={view.files} />
        </div>
      )}
      <p className="text-muted">{view.note}</p>
      <p role="status" className="text-active empty:hidden">
        {view.pending}
      </p>
      {!view.noUnsaved && (
        <div className="flex flex-col gap-1 min-w-0">
          <p className="text-muted">未保存的缓冲</p>
          <CommitFiles files={view.unsaved} />
        </div>
      )}
      <label htmlFor="git-commit-message" className="text-muted">
        提交信息（必填）
      </label>
      <textarea
        ref={textareaRef}
        id="git-commit-message"
        {...LITERAL}
        required
        rows={3}
        placeholder="输入提交信息…"
        value={view.message}
        disabled={props.panel.state.working}
        onChange={(event) => setMessage(event.target.value)}
        className="du-commit-msg"
      />
      <p role="status" className="text-muted empty:hidden">
        {view.reason}
      </p>
      <div className="du-commit-f flex items-center justify-between gap-2">
        <Button
          size="sm"
          variant="primary"
          disabled={view.disabled}
          onClick={() => void afterCommit(props.panel.control.request(view.action), setMessage)}
        >
          提交已暂存改动
        </Button>
      </div>
    </section>
  );
}

function CommitFiles({ files }: { files: string[] }) {
  return (
    <div className="flex flex-wrap gap-1 min-w-0">
      {files.map((file) => (
        <Tag key={file} tone="outline" className="max-w-full truncate font-mono">
          {file}
        </Tag>
      ))}
    </div>
  );
}
