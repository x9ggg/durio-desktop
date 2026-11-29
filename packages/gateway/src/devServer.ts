// 宿主内置工具 `dev_server`（票 65 方案 A；票 16「工具定义声明取消、超时、等待输入与后台语义」）。
// Gateway 不启动、停止或探测任何进程：请求原样交给宿主（`serviceRequested`），宿主以同一 toolCallId 回复。
// 宿主在服务就绪、失败或核对期限（60 s）到达时回复；服务在后台继续运行，归属本 Run，Run 结束且未被接管时由宿主收束。
// 票 66 裁定 Q1：`keep` 请用户把本 Run 的服务保留为后台作业，宿主在用户答复后回复。
import { defineTool, type AgentToolResult, type ToolDefinition } from '@earendil-works/pi-coding-agent';
import type { ServiceRequest } from '@durio/protocol';
import { askHost, fetched, modelCallId, type HostLink } from './hostCall.ts';

const DESCRIPTION =
  'Run a long-lived development server for this run, or stop or check one it started. `start` runs `command` in ' +
  'the workspace and returns once the server is ready on `port` (it must listen on 127.0.0.1 or localhost there and ' +
  'answer HTTP), once it fails, or after 60 seconds, with the instance id and its actual address or the reason. The ' +
  'server keeps running in the background after `start` returns, owned by this run; the host stops it when the run ' +
  'ends. Listening on a port is outside the default scope: the user must approve that port, so say why in ' +
  '`purpose`. `stop` and `status` take the `instanceId` that `start` returned and only reach servers this run ' +
  'started. To keep a server running after this run ends (for example so the user can keep using it in a ' +
  'browser), call `keep` with its `instanceId`: the user is asked to approve keeping it as a background job with ' +
  'its own grant; if they approve it is no longer stopped when the run ends, otherwise it stays with this run. ' +
  'Do not use `bash` for servers: a bash command is stopped when it ends or times out.';

const MIN_PORT = 1;
const MAX_PORT = 65535;

const PARAMETERS = {
  type: 'object',
  properties: {
    action: { type: 'string', enum: ['start', 'stop', 'status', 'keep'] },
    command: { type: 'string', description: 'start: the shell command that runs the server in the foreground.' },
    port: {
      type: 'integer',
      minimum: MIN_PORT,
      maximum: MAX_PORT,
      description: 'start: the loopback port it listens on.',
    },
    purpose: { type: 'string', description: 'start: why the server is needed; shown to the user.' },
    instanceId: { type: 'string', description: 'stop / status / keep: the instance id returned by start.' },
  },
  required: ['action'],
} as unknown as ToolDefinition['parameters'];

export type Params = { action: string; command?: string; port?: number; purpose?: string; instanceId?: string };

/** 模型给出的参数 → 宿主的请求；缺了必需的参数或端口越界时为原因（不交给宿主）。 */
export function requestOf({ action, command, port, purpose = '', instanceId }: Params): ServiceRequest | string {
  if (action === 'start') {
    if (typeof command !== 'string' || !command || port === undefined) return 'start needs `command` and `port`';
    if (typeof port !== 'number' || !Number.isInteger(port) || port < MIN_PORT || port > MAX_PORT) {
      return `start \`port\` must be an integer between ${MIN_PORT} and ${MAX_PORT}`;
    }
    if (typeof purpose !== 'string') return 'start `purpose` must be a string';
    return { action, command, port, purpose };
  }
  if (action === 'stop' || action === 'status' || action === 'keep') {
    if (typeof instanceId !== 'string' || !instanceId) return `${action} needs \`instanceId\``;
    return { action, instanceId };
  }
  return `unknown action ${action}`;
}

/** 本 Run 的 `dev_server`：退出码 0 为成功；其余（未确认、失败、不是本 Run 的实例）与宿主的拒绝都是失败的结果。 */
export function devServerTool(link: HostLink): ToolDefinition {
  return defineTool({
    name: 'dev_server',
    label: 'dev_server',
    description: DESCRIPTION,
    parameters: PARAMETERS,
    execute: async (toolCallId, params, signal): Promise<AgentToolResult<unknown>> => {
      const request = requestOf(params as Params);
      if (typeof request === 'string') throw new Error(request);
      const { result } = await askHost(
        link,
        toolCallId,
        { type: 'serviceRequested', callId: toolCallId, modelCallId: modelCallId(toolCallId), request },
        { signal },
      );
      if (result.kind === 'failed') throw new Error(result.detail);
      const text = (await fetched(toolCallId, result.output, link.outputs)).toString('utf8').trim();
      if (result.exitCode !== 0) throw new Error(text);
      return { content: [{ type: 'text', text }], details: undefined };
    },
  });
}
