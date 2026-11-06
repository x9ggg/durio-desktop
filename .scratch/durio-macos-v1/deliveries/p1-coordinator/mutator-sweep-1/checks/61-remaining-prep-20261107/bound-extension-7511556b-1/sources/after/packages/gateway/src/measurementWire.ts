// Measurement-only control socket peer. Malformed/replayed requests are explicitly synthetic;
// Pi 1.4 Operations do not naturally produce these inputs. No host internals or replies are used.
import { existsSync, mkdirSync, renameSync, writeFileSync } from 'node:fs';
import { isAbsolute, join } from 'node:path';
import type { GatewayFrame } from '@durio/protocol';
import type { GatewayEvent, RunCommand, SendEvent } from './control.ts';

type RunFrame = Extract<GatewayFrame, { type: 'runEvent' }>;
type FileFrame = RunFrame & { event: Extract<RunFrame['event'], { type: 'fileOpRequested' }> };
type Mode = 'repeat-first' | 'overlap' | 'nonread-edit' | 'hold-next';
type Lane = {
  runId: string; mode: Mode; listPath?: string;
  originals: RunFrame[]; sent: RunFrame[]; synthetic: RunFrame[]; held: RunFrame[];
  mappings: { wire: number; original: number }[]; shifted: number; lastOriginal: number;
  first?: FileFrame; holding: boolean; released: boolean; injected: boolean;
  incoming: RunCommand[]; send: SendEvent;
};

export function measurementWire(root: string) {
  if (!root || !isAbsolute(root)) throw new Error('measurement directory must be absolute');
  mkdirSync(root, { recursive: true, mode: 0o700 });
  const lanes = new Map<string, Lane>();
  let closed = false;
  const save = (lane: Lane) => {
    const { send: _send, ...journal } = lane;
    const target = join(root, `${lane.runId}.json`);
    writeFileSync(`${target}.new`, JSON.stringify(journal));
    renameSync(`${target}.new`, target);
  };
  const transmit = (lane: Lane, original: RunFrame, synthetic = false) => {
    const frame = { ...original, seq: synthetic ? lane.lastOriginal + lane.shifted : original.seq + lane.shifted };
    lane.mappings.push({ wire: frame.seq, original: synthetic ? lane.lastOriginal : original.seq });
    lane.sent.push(frame);
    if (synthetic) lane.synthetic.push(frame);
    lane.send(frame); // runControlChannel writes this exact JSON frame to its actual Unix socket.
  };
  const release = (lane: Lane) => {
    lane.released = true;
    lane.holding = false;
    for (const frame of lane.held.splice(0)) transmit(lane, frame);
    save(lane);
  };
  const inject = (lane: Lane) => {
    if (!lane.first || lane.injected || !['repeat-first', 'overlap'].includes(lane.mode)) return;
    lane.injected = true;
    lane.shifted += 1;
    const frame = structuredClone(lane.first);
    if (lane.mode === 'overlap') {
      frame.event.step = 1;
      frame.event.last = true;
      frame.event.op = { kind: 'abandon', detail: 'measurement explicit overlapping control request' };
    }
    transmit(lane, frame, true);
    save(lane);
  };
  // Each lane is synchronous and independent. Holding one Run never awaits or blocks another Run.
  const tick = () => {
    if (closed) return;
    for (const lane of lanes.values()) {
      if (existsSync(join(root, `inject-${lane.runId}`))) inject(lane);
      if (!lane.released && (existsSync(join(root, 'release-all')) || existsSync(join(root, `release-${lane.runId}`)))) release(lane);
    }
    const state = { closed: false, lanes: [...lanes.values()].map(({ runId, held, injected, released }) => ({ runId, held: held.length, injected, released })) };
    writeFileSync(join(root, 'state.json.new'), JSON.stringify(state));
    renameSync(join(root, 'state.json.new'), join(root, 'state.json'));
  };
  const timer = setInterval(tick, 10);
  return {
    command(command: RunCommand, send: SendEvent): RunCommand {
      if (command.type === 'startRun') {
        const matched = /(?:^|\s)durio-measurement-mode=(repeat-first|overlap|nonread-edit|hold-next)(?:\s|$)/.exec(command.input);
        if (matched) {
          if (!/^[a-zA-Z0-9-]+$/.test(command.runId)) throw new Error('invalid measurement Run identity');
          const listPath = /(?:^|\s)durio-measurement-list=([^\s]+)/.exec(command.input)?.[1];
          if (matched[1] === 'nonread-edit' && (!listPath || !isAbsolute(listPath))) throw new Error('missing synthetic list directory');
          const lane: Lane = { runId: command.runId, mode: matched[1] as Mode, listPath,
            originals: [], sent: [], synthetic: [], held: [], mappings: [], shifted: 0, lastOriginal: 0,
            holding: false, released: false, injected: false, incoming: [], send };
          lanes.set(command.runId, lane);
          save(lane);
        }
        return command;
      }
      const lane = lanes.get(command.runId);
      if (!lane) return command;
      lane.incoming.push(structuredClone(command));
      if (command.type === 'runEventsAcked') {
        const original = lane.mappings.filter((entry) => entry.wire <= command.seq).at(-1)?.original ?? 0;
        save(lane);
        return { ...command, seq: original };
      }
      save(lane);
      return command;
    },
    event(event: GatewayEvent, send: SendEvent) {
      if (event.type !== 'runEvent') return send(event);
      const lane = lanes.get(event.runId);
      if (!lane) return send(event);
      lane.originals.push(structuredClone(event));
      lane.lastOriginal = event.seq;
      if (event.event.type === 'fileOpRequested' && event.event.step === 0 && !lane.first) lane.first = structuredClone(event) as FileFrame;
      if (lane.mode === 'hold-next' && !lane.released && (lane.holding || (event.event.type === 'fileOpRequested' && event.event.step > 0))) {
        lane.holding = true;
        lane.held.push(structuredClone(event));
        save(lane);
        return;
      }
      if (lane.mode === 'nonread-edit' && event.event.type === 'fileOpRequested' && event.event.step === 0) {
        const changed = structuredClone(event) as FileFrame;
        changed.event.op = { kind: 'list', path: lane.listPath! };
        // Deliberately not a Read: this input probes the host protocol contract, not Pi's Operations.
        lane.synthetic.push(structuredClone(changed));
        transmit(lane, changed);
      } else transmit(lane, event);
      save(lane);
    },
    close() {
      clearInterval(timer);
      closed = true;
      // A valid test requests release-all and waits for every lane before normal Gateway shutdown.
      // close does not conceal a held frame: its count remains in the final journal.
      writeFileSync(join(root, 'closed.json'), JSON.stringify({ closed: true, held: [...lanes.values()].reduce((n, lane) => n + lane.held.length, 0) }));
    },
  };
}
