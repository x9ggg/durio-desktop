import type { GitComparison } from '@durio/protocol';
import type { GitChangeGroup, GitChangeRow } from './gitChangesView.ts';
import { GitDiscardButton, GitStagingCheckbox, type GitPanelControls } from './GitPanelControls.tsx';
import { gitPanelNotice } from './gitPanelView.ts';
import type { GitTreeView } from './gitTreeView.ts';
import { splitFilePath } from './reviewView.ts';
import type { TurnDraft } from './turnContextView.ts';
import { Button, Icon, Notice, Tag } from './ui/index.ts';

type Controls = { panel: GitPanelControls; git: GitTreeView; workspaceId: string | undefined };

export function GitChangesPanel(
  props: {
    groups: GitChangeGroup[];
    open: (path: string, comparison: GitComparison) => void;
    resolve: (draft: TurnDraft) => void;
  } & Controls,
) {
  const panelNotice = gitPanelNotice(props.panel.state, 'changes');
  return (
    <div className="du-rpanel-section">
      {panelNotice && (
        <Notice tone="info" className="du-rpanel-notice">
          <pre className="whitespace-pre-wrap break-all font-sans text-xs">{panelNotice}</pre>
        </Notice>
      )}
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
    <section className="du-rpanel-card text-xs" aria-label={group.label}>
      <div className="du-nav-h du-nav-h-row">
        <span className="truncate">
          {group.label} · {group.rows.length}
        </span>
        {group.resolve && (
          <Button size="sm" variant="ghost" onClick={() => resolve(group.resolve!)}>
            让 durio 解决
          </Button>
        )}
      </div>
      <p className="text-xs text-muted">{group.compared}</p>
      <ul className="flex flex-col gap-1 min-w-0">
        {group.rows.map((row) => (
          <li key={row.path} className="min-w-0">
            {comparison ? (
              <StagedOrUnstagedRow
                row={row}
                comparison={comparison}
                open={open}
                panel={panel}
                git={git}
                workspaceId={workspaceId}
              />
            ) : (
              <ConflictRow row={row} panel={panel} />
            )}
          </li>
        ))}
      </ul>
    </section>
  );
}

function StagedOrUnstagedRow({
  row,
  comparison,
  open,
  panel,
  git,
  workspaceId,
}: {
  row: GitChangeRow;
  comparison: 'indexToHead' | 'worktreeToIndex';
  open: (path: string, comparison: GitComparison) => void;
} & Controls) {
  const { dir, name } = splitFilePath(row.path);
  return (
    <>
      <div className="du-change-row">
        <GitStagingCheckbox panel={panel} git={git} workspaceId={workspaceId} path={row.path} comparison={comparison} />
        <button
          type="button"
          onClick={() => open(row.path, comparison)}
          className="du-change"
          title={`${row.path}（查看 Diff）`}
        >
          <Icon name="file" size={14} />
          <span className="du-change-p">
            {dir && <span className="du-change-dir">{dir}</span>}
            <span className="du-change-name">{name}</span>
          </span>
          <span className="du-change-n">{row.status}</span>
        </button>
        <div className="du-change-acts">
          <GitDiscardButton panel={panel} git={git} workspaceId={workspaceId} path={row.path} />
        </div>
      </div>
      {row.badges.length > 0 && (
        <div className="du-change-meta">
          {row.badges.map((badge) => (
            <Tag key={badge} tone="outline" className="du-rp-tag-active">
              {badge}
            </Tag>
          ))}
        </div>
      )}
    </>
  );
}

function ConflictRow({ row, panel }: { row: GitChangeRow; panel: GitPanelControls }) {
  const { dir, name } = splitFilePath(row.path);
  return (
    <div className="flex flex-col gap-1 min-w-0">
      <div className="du-change-row">
        <div className="du-change flex-1 min-w-0">
          <Icon name="alert" size={14} />
          <span className="du-change-p">
            {dir && <span className="du-change-dir">{dir}</span>}
            <span className="du-change-name">{name}</span>
          </span>
          <span className="du-change-n">{row.status}</span>
        </div>
        {row.resolve && (
          <div className="du-change-acts">
            <Button
              size="sm"
              variant="ghost"
              disabled={panel.state.working}
              onClick={() => void panel.control.request(row.resolve!.action)}
            >
              标记为已解决
            </Button>
          </div>
        )}
      </div>
      {(row.badges.length > 0 || row.resolve?.hint) && (
        <div className="du-change-meta">
          {row.badges.map((badge) => (
            <Tag key={badge} tone="outline" className="du-rp-tag-active">
              {badge}
            </Tag>
          ))}
          {row.resolve?.hint && <span className="text-xs text-muted">{row.resolve.hint}</span>}
        </div>
      )}
    </div>
  );
}
