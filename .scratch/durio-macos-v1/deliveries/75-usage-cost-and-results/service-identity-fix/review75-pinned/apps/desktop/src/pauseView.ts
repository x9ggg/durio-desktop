// 暂停与继续的展示规则（纯函数，票 58）。全部来自宿主记录；界面不推断执行是否已到达边界。
import type { RunControlAnswer, RunControlKind, RunControlOutcome, RunControlView, RunSummary } from '@durio/protocol';
import type { ToneText } from './approvalView.ts';
import type { Tone } from './runView.ts';

const PAUSING =
  '已不再开启新步骤；在途的模型调用或命令到达可继续边界后才算已暂停。Run 尚未结束，命令照常跑完、结果照常记下';
const PAUSED =
  '已到达可继续边界。Run 尚未结束：命令进程没有被挂起，写入归属与授权仍保留；暂停期间批准不会让它继续，须明确继续';

/** Run 的暂停两态（正在暂停／已暂停）；没有未结束的暂停为 null。 */
export function pauseLine(run: RunSummary): { tone: Tone; label: string; detail: string } | null {
  switch (run.pause?.state) {
    case 'pausing':
      return { tone: 'active', label: '正在暂停', detail: PAUSING };
    case 'paused':
      return { tone: 'active', label: '已暂停', detail: PAUSED };
    default:
      return null;
  }
}

/** 一个控制按钮：暂停，或继续某一次暂停（宿主按它核对，不解除另一次）。 */
export type ControlButton = { kind: 'pause'; label: string } | { kind: 'resume'; label: string; pauseId: string };

/** 可用的控制：尚未结束且没有暂停的 Run 可以暂停；有暂停时只能继续这一次暂停。 */
export function controlButtons(run: RunSummary): ControlButton[] {
  if (run.pause) return [{ kind: 'resume', label: '继续', pauseId: run.pause.pauseId }];
  const unfinished = run.status.state === 'accepted' || run.status.state === 'running';
  return unfinished ? [{ kind: 'pause', label: '暂停' }] : [];
}

/** 按钮对应的宿主命令：暂停每次点击铸造新的幂等键（`mint`），继续指明继续的是哪一次暂停。 */
export function controlRequest(
  runId: string,
  button: ControlButton,
  mint: () => string,
): { command: string; args: Record<string, string> } {
  if (button.kind === 'pause') return { command: 'pause_run', args: { runId, idempotencyKey: mint() } };
  return { command: 'resume_run', args: { runId, pauseId: button.pauseId } };
}

const APPLIED: Record<RunControlKind, string> = {
  pause: '暂停已受理：不再开启新步骤',
  resume: '已继续：核对通过，原 Run 继续推进',
};

/** 宿主对一次控制请求的答复。 */
export function controlAnswerLine(kind: RunControlKind, answer: RunControlAnswer): ToneText {
  const { outcome } = answer;
  if (outcome.kind === 'applied') return { tone: 'ok', text: APPLIED[kind] };
  if (outcome.kind === 'needsRebuild') {
    return { tone: 'err', text: `原执行不能继续：${outcome.detail}。宿主不会自动创建新 Run 或重放动作` };
  }
  return { tone: outcomeTone(outcome), text: outcomeText(outcome) };
}

const KIND: Record<RunControlKind, string> = { pause: '暂停', resume: '继续' };

/** 已记录的控制请求，按请求顺序。 */
export function controlHistory(controls: RunControlView[]): ToneText[] {
  return controls.map((c) => ({ tone: outcomeTone(c.outcome), text: `${KIND[c.kind]} · ${historyText(c.outcome)}` }));
}

function outcomeTone(outcome: RunControlOutcome): Tone {
  return outcome.kind === 'applied' || outcome.kind === 'repeated' ? 'ok' : 'err';
}

function outcomeText(outcome: RunControlOutcome): string {
  switch (outcome.kind) {
    case 'applied':
      return '已生效';
    case 'repeated':
      return '同一请求此前已生效，本次不再生效';
    case 'refused':
      return `未生效：${outcome.detail}`;
    case 'needsRebuild':
      return `需要重建：${outcome.detail}`;
  }
}

function historyText(outcome: RunControlOutcome): string {
  return outcome.kind === 'repeated' ? '重复，不再生效' : outcomeText(outcome);
}
