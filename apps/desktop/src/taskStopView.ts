// 任务级停止（stop_task）逐项报告的纯视图投影（票 174）。
import type { AssociatedBackgroundJob, TaskStopItem, TaskStopItemKind, TaskStopReport } from '@durio/protocol';
import type { Tone } from './runView.ts';

export type TaskStopSection = {
  readonly key: string;
  readonly title: string;
  readonly tone: Tone;
  readonly items: readonly TaskStopItem[];
};

export type AssociatedJobRow = {
  readonly jobId: string;
  readonly command: string;
  readonly workspaceLabel: string;
  readonly stateLabel: string;
  readonly accessBadge: string;
};

export type TaskStopSummary = {
  readonly tone: Tone;
  readonly headline: string;
  readonly sections: readonly TaskStopSection[];
  readonly associatedJobs: readonly AssociatedJobRow[];
};

const KIND_LABEL: Record<TaskStopItemKind, string> = {
  run: 'Run',
  queuedRun: '排队 Run',
  unsettledProcess: '未决进程',
  backgroundJob: '后台作业',
};

const JOB_STATE_LABEL: Record<string, string> = {
  running: '运行中',
  suspended: '进程组已挂起',
  stopping: '正在停止',
  pendingUnsettled: '收束未决',
};

export function taskStopKindLabel(kind: TaskStopItemKind): string {
  return KIND_LABEL[kind];
}

export function associatedJobRow(job: AssociatedBackgroundJob): AssociatedJobRow {
  return {
    jobId: job.jobId,
    command: job.command,
    workspaceLabel: job.workspaceLabel,
    stateLabel: JOB_STATE_LABEL[job.state] ?? job.state,
    accessBadge: job.readOnlyVerified ? '已核实只读' : '可写（持写锁）',
  };
}

export function summarizeTaskStopReport(report: TaskStopReport): TaskStopSummary {
  const sections: TaskStopSection[] = [];
  const push = (key: string, title: string, tone: Tone, items: readonly TaskStopItem[]) => {
    if (items.length > 0) sections.push({ key, title, tone, items });
  };
  push('stopping', '正在停止', 'active', report.stopping);
  push('stopped', '已停止', 'ok', report.stopped);
  push('cancelledQueued', '已取消排队', 'ok', report.cancelledQueued);
  push('pendingUnsettled', '收束未决', 'err', report.pendingUnsettled);
  push('skipped', '已跳过', 'active', report.skipped);
  push('failed', '停止失败', 'err', report.failed);

  const tone: Tone =
    report.failed.length > 0 || report.pendingUnsettled.length > 0
      ? 'err'
      : report.stopping.length > 0 || report.skipped.length > 0
        ? 'active'
        : 'ok';

  const parts: string[] = [];
  if (report.stopping.length > 0) parts.push(`正在停止 ${report.stopping.length} 项`);
  if (report.stopped.length > 0) parts.push(`已停止 ${report.stopped.length} 项`);
  if (report.cancelledQueued.length > 0) parts.push(`已取消排队 ${report.cancelledQueued.length} 项`);
  if (report.pendingUnsettled.length > 0) parts.push(`收束未决 ${report.pendingUnsettled.length} 项`);
  if (report.skipped.length > 0) parts.push(`已跳过 ${report.skipped.length} 项`);
  if (report.failed.length > 0) parts.push(`失败 ${report.failed.length} 项`);

  const associatedJobs = report.associatedBackgroundJobs.map(associatedJobRow);
  if (associatedJobs.length > 0 && !report.includeBackgroundJobs) {
    parts.push(`另有 ${associatedJobs.length} 个关联后台作业保持运行`);
  }

  const headline = parts.length > 0 ? parts.join(' · ') : '该任务当前没有活跃 Run、排队项或关联后台作业需要停止';

  return { tone, headline, sections, associatedJobs };
}
