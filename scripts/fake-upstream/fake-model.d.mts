// fake-model.mjs 的类型声明，供 TS 测试导入。
export declare const SCENARIOS: readonly string[];
export type CapturedRequest = {
  ts: string;
  method: string;
  url: string;
  authOk: boolean;
  headers: Record<string, string>;
  body: string;
  bodyBytes: number;
  scenario: string;
};
export declare function startFakeModel(options: { upstreamKey: string }): Promise<{
  port: number;
  state: { requests: CapturedRequest[] };
  usage: Record<string, unknown>;
  close: () => Promise<void>;
}>;
