import type { GitComparison } from '@durio/protocol';
import type { GitChangeGroup, GitChangeRow } from './gitChangesView.ts';
import type { TurnDraft } from './turnContextView.ts';

export function GitChangesPanel(props: {
  groups: GitChangeGroup[];
  open: (path: string, comparison: GitComparison) => void;
  resolve: (draft: TurnDraft) => void;
}) {
  return (
    <div className="mt-3 flex flex-col gap-3">
      {props.groups.map((group) => (
        <ChangeGroup key={group.label} group={group} open={props.open} resolve={props.resolve} />
      ))}
    </div>
  );
}

function ChangeGroup({
  group,
  open,
  resolve,
}: {
  group: GitChangeGroup;
  open: (path: string, comparison: GitComparison) => void;
  resolve: (draft: TurnDraft) => void;
}) {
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
          <li key={row.path}>
            {comparison ? (
              <button
                type="button"
                onClick={() => open(row.path, comparison)}
                className="flex w-full items-center gap-2 rounded bg-base px-2 py-1.5 text-left"
              >
                <ChangeRow row={row} />
                <span className="ml-auto shrink-0 text-body">查看 Diff</span>
              </button>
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
