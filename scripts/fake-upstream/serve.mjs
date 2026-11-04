// 以独立进程运行假上游：合成凭证取自环境变量 DURIO_FAKE_UPSTREAM_KEY，启动后在 stdout 输出一行 {"port":N}。
// 同时给出 DURIO_FAKE_UPSTREAM_TLS_CERT／_KEY（PEM，测试生成的证书）时另开 https 监听，就绪行带 tlsPort。
// DURIO_FAKE_UPSTREAM_PORT 指定 http 端口（默认由系统分配）；被占用时以错误退出，不换端口。
// 宿主行为测试与 tauri dev 手动验证共用；只用于测试配置，不连接任何真实模型服务。
import { startFakeModel } from './fake-model.mjs';

const upstreamKey = process.env.DURIO_FAKE_UPSTREAM_KEY;
if (!upstreamKey) {
  console.error('DURIO_FAKE_UPSTREAM_KEY is required (a synthetic key)');
  process.exit(2);
}
const { DURIO_FAKE_UPSTREAM_TLS_CERT: cert, DURIO_FAKE_UPSTREAM_TLS_KEY: key } = process.env;
const port = Number(process.env.DURIO_FAKE_UPSTREAM_PORT ?? 0);
const fake = await startFakeModel({ upstreamKey, port, ...(cert && key && { tls: { cert, key } }) });
console.log(JSON.stringify({ port: fake.port, tlsPort: fake.tlsPort }));
process.on('SIGTERM', () => fake.close().then(() => process.exit(0)));
process.stdin.on('end', () => fake.close().then(() => process.exit(0)));
process.stdin.resume();
