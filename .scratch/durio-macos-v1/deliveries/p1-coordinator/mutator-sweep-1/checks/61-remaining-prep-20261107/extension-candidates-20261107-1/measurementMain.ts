// Measurement-only Gateway entry. Pi and the authenticated control socket are unchanged.
// The explicit input marker enables a protocol robustness peer or a FIFO frame lane.
import { ENV_TOKEN, type Capabilities } from '@durio/protocol';
import { readControlConfig, runControlChannel } from './control.ts';
import { createPiRuns, piSdkProvider } from './piRuns.ts';
import { measurementWire } from './measurementWire.ts';

const config = readControlConfig(process.env);
delete process.env[ENV_TOKEN];
const capabilities: Capabilities = { agentProviders: [piSdkProvider()] };
const runs = createPiRuns({
  home: process.env.HOME ?? process.cwd(),
  host: { socketPath: config.socketPath, instanceId: config.instanceId },
});
const wire = measurementWire(process.argv[2]!);
try {
  const outcome = await runControlChannel(config, capabilities, {
    onCommand: (command, send) => {
      const mapped = wire.command(command, send);
      runs.handle(mapped, (event) => wire.event(event, send));
    },
  });
  console.log(`measurement control ended: ${outcome.kind}`);
} finally {
  wire.close();
}
process.exit();
