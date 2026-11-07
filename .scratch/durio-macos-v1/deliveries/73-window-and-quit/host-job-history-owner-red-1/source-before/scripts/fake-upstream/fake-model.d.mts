// fake-model.mjs 的类型声明，供 TS 测试导入。
export declare const SCENARIOS: readonly string[];
export declare const TOOL_SCENARIOS: Record<
  string,
  {
    /** Pi 的工具名；没有时为 bash（以 `command` 等组成参数）。 */
    tool?: string;
    /** 非 bash 工具的调用参数。 */
    args?: Record<string, unknown> | ((body: string) => Record<string, unknown>);
    command?: string;
    access?: { path: string; action: 'read' | 'write' }[];
    purpose?: string;
    timeout?: number;
    next?: string;
    /** 提出调用的响应流在第一个事件之后停住，直到 POST `/__fake/release`。 */
    held?: boolean;
    accepts: (output: string) => boolean;
    reply: string | ((output: string) => string);
  }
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
  /** 合成凭证；逗号分隔的几把都通过认证（票 70 凭证轮换）。 */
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
