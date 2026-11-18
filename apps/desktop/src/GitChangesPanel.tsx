import type { GitComparison } from '@durio/protocol';
import type { GitChangeGroup, GitChangeRow } from './gitChangesView.ts';
import { GitDiscardButton, GitStagingCheckbox, type GitPanelControls } from './GitPanelControls.tsx';
import { gitPanelNotice } from './gitPanelView.ts';
import type { GitTreeView } from './gitTreeView.ts';
import type { TurnDraft } from './turnContextView.ts';

type Controls = { panel: GitPanelControls; git: GitTreeView; workspaceId: string | undefined };

export function GitChangesPanel(
  props: {
    groups: GitChangeGroup[];
    open: (path: string, comparison: GitComparison) => void;
    resolve: (draft: TurnDraft) => void;
  } & Controls,
) {
  return (
    <div className="mt-3 flex flex-col gap-3">
      <pre role="status" className="whitespace-pre-wrap break-all text-xs text-body empty:hidden">
        {gitPanelNotice(props.panel.state, props.git, 'changes')}
      </pre>
      {props.groups.map((group) => (
        <ChangeGroup
          key={group.label}
          group={group}
          open={props.open}
          resolve={props.resolve}
          panel={props.panel}
          git={props.git}
          workspaceId={props.workspaceId}
        />
      ))}
    </div>
  );
}

function ChangeGroup({
  group,
  open,
  resolve,
  panel,
  git,
  workspaceId,
}: {
  group: GitChangeGroup;
  open: (path: string, comparison: GitComparison) => void;
  resolve: (draft: TurnDraft) => void;
} & Controls) {
  const comparison = group.comparison;
  return (
    <section className="rounded-md bg-subtle p-3 text-xs" aria-label={group.label}>
      <h3 className="font-medium text-primary">
        {group.label} · {group.rows.length}
      </h3>
      <p className="mt-1 text-muted">{group.compared}</p>
      <ResolutionButton draft={group.resolve} prepare={resolve} />
      <ul className="mt-2 flex flex-col gap-2">
        {group.rows.map((row) => (
          <li key={row.path} className="flex items-center gap-2">
            {comparison ? (
              <>
                <GitStagingCheckbox
                  panel={panel}
                  git={git}
                  workspaceId={workspaceId}
                  path={row.path}
                  comparison={comparison}
                />
                <button
                  type="button"
                  onClick={() => open(row.path, comparison)}
                  className="flex w-full items-center gap-2 rounded bg-base px-2 py-1.5 text-left"
                >
                  <ChangeRow row={row} />
                  <span className="ml-auto shrink-0 text-body">查看 Diff</span>
                </button>
                <GitDiscardButton panel={panel} git={git} workspaceId={workspaceId} path={row.path} />
              </>
            ) : (
              <div className="flex flex-wrap items-center gap-2 rounded bg-base px-2 py-1.5">
                <ChangeRow row={row} />
                <MarkResolved row={row} panel={panel} />
              </div>
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

function ResolutionButton({ draft, prepare }: { draft: TurnDraft | undefined; prepare: (draft: TurnDraft) => void }) {
  if (!draft) return null;
  return (
    <button type="button" className="mt-2 rounded-md border border-line px-2 py-1" onClick={() => prepare(draft)}>
      让 durio 解决
    </button>
  );
}

function ChangeRow({ row }: { row: GitChangeRow }) {
  return (
    <>
      <span className="text-muted">{row.status}</span>
      <span className="font-mono break-all text-primary">{row.path}</span>
      {row.badges.map((badge) => (
        <span key={badge} className="rounded bg-subtle px-1 text-active">
          {badge}
        </span>
      ))}
    </>
  );
}

function MarkResolved({ row, panel }: { row: GitChangeRow; panel: GitPanelControls }) {
  if (!row.resolve) return null;
  const { action, hint } = row.resolve;
  return (
    <>
      <button
        type="button"
        className="ml-auto shrink-0 rounded-md border border-line px-2 py-1 disabled:opacity-40"
        disabled={panel.state.working}
        onClick={() => void panel.control.request(action)}
      >
        标记为已解决
      </button>
      <span className="basis-full text-muted empty:hidden">{hint}</span>
    </>
  );
}
