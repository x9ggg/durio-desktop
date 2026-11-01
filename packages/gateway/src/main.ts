// Gateway 进程入口。stdout／stderr 只作日志由宿主收集，不承载控制协议，也不输出 token。
import { ENV_TOKEN, type Capabilities } from '@durio/protocol';
import { readControlConfig, runControlChannel } from './control.ts';

/** 本票尚未接入任何 Agent Provider；Pi SDK adapter 由票 44 接入后再声明。 */
const capabilities: Capabilities = { agentProviders: [] };

const config = readControlConfig(process.env);
delete process.env[ENV_TOKEN]; // 不让后续子进程继承。

const outcome = await runControlChannel(config, capabilities, () =>
  console.log(`gateway ${config.instanceId} connected (node ${process.version})`),
);

switch (outcome.kind) {
  case 'rejected':
    console.error(`gateway ${config.instanceId} rejected by host: ${JSON.stringify(outcome.reason)}`);
    process.exitCode = 3;
    break;
  case 'protocolError':
    console.error(`gateway ${config.instanceId} closed the control channel: ${outcome.detail}`);
    process.exitCode = 4;
    break;
  case 'hostGone':
    console.log(`gateway ${config.instanceId} control channel closed; exiting`);
}
