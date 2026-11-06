// Gateway 进程入口。stdout／stderr 只作日志由宿主收集，不承载控制协议，也不输出 token。
import { ENV_TOKEN, type Capabilities } from '@durio/protocol';
import { readControlConfig, runControlChannel } from './control.ts';
import { createPiRuns, piSdkProvider } from './piRuns.ts';

/** 实际接入的 Agent Provider：Pi SDK（版本为运行时实际加载的版本）。 */
const capabilities: Capabilities = { agentProviders: [piSdkProvider()] };

const config = readControlConfig(process.env);
delete process.env[ENV_TOKEN]; // 不让后续子进程继承。
const runs = createPiRuns({
  home: process.env.HOME ?? process.cwd(),
  host: { socketPath: config.socketPath, instanceId: config.instanceId },
});

const outcome = await runControlChannel(config, capabilities, {
  onWelcome: () => console.log(`gateway ${config.instanceId} connected (node ${process.version})`),
  onCommand: (command, send) => runs.handle(command, send),
});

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
// 宿主已不在：进行中的 Pi 会话没有可交付的去处，直接退出。
process.exit();
