// serve.mjs 的固定端口：票 69 真实钥匙串验收 B 把假上游写死在一个本机端口上，被占用时必须停止，
// 不能悄悄换到别的端口（否则界面里填的地址会指向别的进程）。
import { strict as assert } from 'node:assert';
import { spawn } from 'node:child_process';
import net from 'node:net';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const SERVE = fileURLToPath(new URL('./serve.mjs', import.meta.url));

/** 在 127.0.0.1 上占住一个系统分配的端口。 */
function occupy() {
  const holder = net.createServer();
  return new Promise((resolve) => holder.listen(0, '127.0.0.1', () => resolve(holder)));
}

const release = (holder) => new Promise((resolve) => holder.close(() => resolve()));

/** 启动 serve.mjs，等到它输出就绪行或退出（先发生的那个）。 */
function serve(port) {
  const child = spawn(process.execPath, [SERVE], {
    env: { ...process.env, DURIO_FAKE_UPSTREAM_KEY: 'synthetic-upstream-key', DURIO_FAKE_UPSTREAM_PORT: String(port) },
    stdio: ['pipe', 'pipe', 'pipe'],
  });
  let stdout = '';
  let stderr = '';
  child.stderr.on('data', (d) => {
    stderr += d;
  });
  const outcome = new Promise((resolve) => {
    child.stdout.on('data', (d) => {
      stdout += d;
      if (stdout.includes('\n')) resolve({ ready: JSON.parse(stdout.split('\n')[0]) });
    });
    child.on('exit', (code) => resolve({ code, stdout, stderr }));
  });
  const stop = () => {
    if (child.exitCode === null) child.kill();
  };
  return { outcome, stop };
}

test('the fake upstream listens on the port it is given', async () => {
  const holder = await occupy();
  const { port } = holder.address();
  await release(holder);
  const server = serve(port);
  try {
    const { ready } = await server.outcome;
    assert.equal(ready?.port, port);
  } finally {
    server.stop();
  }
});

test('an occupied port stops the fake upstream instead of moving it to another port', async () => {
  const holder = await occupy();
  const { port } = holder.address();
  const server = serve(port);
  try {
    const result = await server.outcome;
    assert.equal(result.ready, undefined, `served elsewhere: ${JSON.stringify(result.ready)}`);
    assert.notEqual(result.code, 0);
    assert.equal(result.stdout, '');
    assert.match(result.stderr, /EADDRINUSE/);
  } finally {
    server.stop();
    await release(holder);
  }
});
