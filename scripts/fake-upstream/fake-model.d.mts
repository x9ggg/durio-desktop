// fake-model.mjs 的类型声明，供 TS 测试导入。
export declare const SCENARIOS: readonly string[];
export declare const TOOL_SCENARIOS: Record<
  string,
  { command: string; accepts: (output: string) => boolean; reply: string }
>;
export type CapturedRequest = {
  ts: string;
  method: string;
  url: string;
  authOk: boolean;
  headers: Record<string, string>;
  body: string;
  bodyBytes: number;
  scenario: string;
  /** 请求带回的工具结果（function_call_output）。 */
  toolResult?: { callId: string; output: string };
};
export declare function startFakeModel(options: {
  upstreamKey: string;
  /** PEM 证书与私钥：另开一个共用处理与捕获状态的 https 监听。 */
  tls?: { cert: string; key: string };
  /** http 监听端口（默认 0 由系统分配）；被占用时拒绝，不换端口。 */
  port?: number;
}): Promise<{
  port: number;
  /** 给出 `tls` 时的 https 端口。 */
  tlsPort?: number;
  state: { requests: CapturedRequest[] };
  usage: Record<string, unknown>;
  close: () => Promise<void>;
}>;
