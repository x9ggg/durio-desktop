import type { GitComparison } from '@durio/protocol';
import type { GitChangeGroup, GitChangeRow } from './gitChangesView.ts';
import { GitDiscardButton, GitStagingCheckbox, type GitPanelControls } from './GitPanelControls.tsx';
import type { GitTreeView } from './gitTreeView.ts';

type Controls = { panel: GitPanelControls; git: GitTreeView; workspaceId: string | undefined };

export function GitChangesPanel(
  props: {
    groups: GitChangeGroup[];
    open: (path: string, comparison: GitComparison) => void;
  } & Controls,
) {
  return (
    <div className="mt-3 flex flex-col gap-3">
      {props.groups.map((group) => (
        <ChangeGroup
          key={group.label}
          group={group}
          open={props.open}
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
  panel,
  git,
  workspaceId,
}: {
  group: GitChangeGroup;
  open: (path: string, comparison: GitComparison) => void;
} & Controls) {
  const comparison = group.comparison;
  return (
    <section className="rounded-md bg-subtle p-3 text-xs" aria-label={group.label}>
      <h3 className="font-medium text-primary">
        {group.label} · {group.rows.length}
      </h3>
      <p className="mt-1 text-muted">{group.compared}</p>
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
              </div>
            )}
          </li>
        ))}
      </ul>
    </section>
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
