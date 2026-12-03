export type StatusDotState = 'running' | 'waiting' | 'failed' | 'ok' | 'idle';

export type StatusTone = 'ok' | 'err' | 'active' | 'muted';

export const STATUS_DOT_LABELS: Readonly<Record<StatusDotState, string>> = {
  running: '运行中',
  waiting: '待审批',
  failed: '失败',
  ok: '正常',
  idle: '空闲',
};

/** 视图语义 tone 到 StatusDot 状态的唯一映射（工作台、过程页与项目页共用）。 */
export const TONE_TO_DOT: Readonly<Record<StatusTone, StatusDotState>> = {
  ok: 'ok',
  err: 'failed',
  active: 'running',
  muted: 'idle',
};
