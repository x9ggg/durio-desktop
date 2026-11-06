// 票 69 真实钥匙串验收两个辅助脚本的分支，全部用合成的 `security` 结果驱动：假 `security` 按次序回放
// 预设的退出码、stdout 与 stderr，并记下每次调用的参数；探测用的测试二进制也是假的。不访问任何真实钥匙串。
//
// 约定：只有「退出码 44 且 stderr 是 The specified item could not be found in the keychain.」算明确不存在；
// 拒绝、不可用、解锁失败与未知错误都停止并原样保留 stderr。
import { strict as assert } from 'node:assert';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const HERE = fileURLToPath(new URL('.', import.meta.url));
const PROBE = join(HERE, 'run-seam-probe.sh');
const PRODUCT = join(HERE, 'product-item.sh');

const NOT_FOUND = {
  exit: 44,
  stderr: 'security: SecKeychainSearchCopyNext: The specified item could not be found in the keychain.\n',
};

/** 明确不存在以外的结果（退出码与 stderr 都是合成的）：一律停止。 */
const REFUSALS = {
  'an authorization failure (-25293)': {
    exit: 51,
    stderr: 'security: SecKeychainSearchCopyNext: The user name or passphrase you entered is not correct.\n',
  },
  'a cancelled prompt (-128)': {
    exit: 128,
    stderr: 'security: SecKeychainSearchCopyNext: User canceled the operation.\n',
  },
  'no user interaction allowed (-25308)': {
    exit: 36,
    stderr: 'security: SecKeychainSearchCopyNext: User interaction is not allowed.\n',
  },
  'a failed unlock': { exit: 1, stderr: 'security: SecKeychainUnlock: The keychain could not be unlocked.\n' },
  'an unknown status': { exit: 1, stderr: 'security: SecKeychainSearchCopyNext: Unknown error -67000.\n' },
  'a missing keychain reported with 44': {
    exit: 44,
    stderr: 'security: SecKeychainSearchCopyNext: The specified keychain could not be found.\n',
  },
  'a 44 without its message': { exit: 44, stderr: '' },
};

function fixture() {
  const root = mkdtempSync(join(tmpdir(), 'durio-keychain-acceptance-'));
  const bin = join(root, 'bin');
  const replies = join(root, 'security');
  const home = join(root, 'home');
  for (const dir of [bin, replies, join(home, '.cargo'), join(root, 'Keychains')]) mkdirSync(dir, { recursive: true });
  const script = (path, body) => {
    writeFileSync(path, `#!/bin/sh\n${body}`);
    chmodSync(path, 0o755);
  };
  // 假 security：第 n 次调用回放 n.exit／n.stdout／n.stderr；参数逐个用制表符隔开记入 calls。
  script(
    join(bin, 'security'),
    `d="$FAKE_SECURITY_DIR"
n=$(( $(cat "$d/count" 2>/dev/null || echo 0) + 1 )); echo "$n" > "$d/count"
printf '%s\\t' "$@" >> "$d/calls"; echo >> "$d/calls"
[ -f "$d/$n.exit" ] || { echo "unexpected security call $n" >&2; exit 99; }
[ -f "$d/$n.stdout" ] && cat "$d/$n.stdout"
[ -f "$d/$n.stderr" ] && cat "$d/$n.stderr" >&2
exit "$(cat "$d/$n.exit")"
`,
  );
  // 旧版脚本会 source $HOME/.cargo/env 再运行 cargo：这里换成只记录调用的假 cargo，保证不碰真实钥匙串。
  script(join(bin, 'cargo'), `echo "$@" >> "${root}/cargo-calls"\n`);
  writeFileSync(join(home, '.cargo', 'env'), `PATH="${bin}:/usr/bin:/bin"; export PATH\n`);
  // 假的测试二进制：记录参数，输出与退出码由 FAKE_PROBE_STDOUT／FAKE_PROBE_EXIT 决定。
  const probe = join(root, 'keychain-probe');
  script(
    probe,
    `printf '%s\\n' "$@" > "${root}/probe-args"\nprintf '%s' "$FAKE_PROBE_STDOUT"\nexit "\${FAKE_PROBE_EXIT:-0}"\n`,
  );
  const keychain = join(root, 'Keychains', 'login.keychain-db');
  writeFileSync(keychain, '');
  return {
    root,
    probe,
    keychain,
    probeSha: createHash('sha256').update(readFileSync(probe)).digest('hex'),
    reply(...outcomes) {
      outcomes.forEach(({ exit, stdout, stderr }, i) => {
        writeFileSync(join(replies, `${i + 1}.exit`), String(exit));
        if (stdout) writeFileSync(join(replies, `${i + 1}.stdout`), stdout);
        if (stderr) writeFileSync(join(replies, `${i + 1}.stderr`), stderr);
      });
    },
    run(scriptPath, args, env = {}) {
      return spawnSync(scriptPath, args, {
        cwd: HERE,
        encoding: 'utf8',
        env: {
          PATH: `${bin}:/usr/bin:/bin`,
          HOME: home,
          DURIO_KEYCHAIN_PROBE: 'authorized',
          DURIO_SECURITY: join(bin, 'security'),
          DURIO_LOGIN_KEYCHAIN: keychain,
          FAKE_SECURITY_DIR: replies,
          ...env,
        },
      });
    },
    calls() {
      const file = join(replies, 'calls');
      return existsSync(file)
        ? readFileSync(file, 'utf8')
            .split('\n')
            .filter(Boolean)
            .map((line) => line.split('\t').slice(0, -1))
        : [];
    },
    probeRan: () => existsSync(join(root, 'probe-args')) || existsSync(join(root, 'cargo-calls')),
  };
}

const read = (...parts) => readFileSync(join(...parts), 'utf8');
const found = (keychain, created = '20991231235959') => ({
  exit: 0,
  stdout: `keychain: "${keychain}"\nversion: 512\nclass: "genp"\nattributes:\n    "acct"<blob>="x"\n    "cdat"<timedate>=0x3230  "${created}Z\\000"\n`,
});

// ── A：run-seam-probe.sh <输出目录> <测试二进制> <其 SHA-256> ──

const SEAM_ITEM = ['-s', 'app.durio.desktop.dev.keychain-probe-69', '-a', 'durio-probe'];

test('the seam probe does nothing without authorization', () => {
  const fx = fixture();
  const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, fx.probeSha], { DURIO_KEYCHAIN_PROBE: '' });
  assert.equal(result.status, 2);
  assert.deepEqual(fx.calls(), []);
  assert.equal(fx.probeRan(), false);
});

test('an explicit item-not-found before and after lets the fixed probe run in the login keychain only', () => {
  const fx = fixture();
  fx.reply(NOT_FOUND, NOT_FOUND);
  const out = join(fx.root, 'out');
  const result = fx.run(PROBE, [out, fx.probe, fx.probeSha], { FAKE_PROBE_STDOUT: 'CREATED\nDELETED\n' });
  assert.equal(result.status, 0, result.stderr);
  const lookup = ['find-generic-password', ...SEAM_ITEM, fx.keychain];
  assert.deepEqual(fx.calls(), [lookup, lookup], 'never -g/-w, always the login keychain path');
  assert.deepEqual(read(fx.root, 'probe-args').trim().split('\n'), [
    '--ignored',
    '--exact',
    'the_login_keychain_keeps_what_the_seam_writes_and_reports_a_missing_item',
    '--test-threads',
    '1',
    '--nocapture',
  ]);
  assert.equal(read(out, 'precheck.stderr.txt'), NOT_FOUND.stderr);
  assert.match(read(out, 'cleanup.txt'), /^confirmed-missing/);
});

test('an existing probe item stops the seam probe before it runs', () => {
  const fx = fixture();
  fx.reply(found('elsewhere'));
  const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, fx.probeSha]);
  assert.equal(result.status, 3);
  assert.equal(fx.probeRan(), false);
});

for (const [name, refusal] of Object.entries(REFUSALS)) {
  test(`a precheck that ends in ${name} stops the seam probe and keeps the security output`, () => {
    const fx = fixture();
    fx.reply(refusal);
    const out = join(fx.root, 'out');
    const result = fx.run(PROBE, [out, fx.probe, fx.probeSha]);
    assert.equal(result.status, 6);
    assert.equal(fx.probeRan(), false);
    assert.equal(read(out, 'precheck.exit.txt').trim(), String(refusal.exit));
    assert.equal(read(out, 'precheck.stderr.txt'), refusal.stderr);
  });
}

test('a probe binary other than the fixed one is not run and nothing is queried', () => {
  const fx = fixture();
  fx.reply(NOT_FOUND, NOT_FOUND);
  const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, '0'.repeat(64)]);
  assert.equal(result.status, 5);
  assert.deepEqual(fx.calls(), []);
  assert.equal(fx.probeRan(), false);
});

test('a missing login keychain file stops the seam probe before any query', () => {
  const fx = fixture();
  const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, fx.probeSha], {
    DURIO_LOGIN_KEYCHAIN: join(fx.root, 'nowhere.keychain-db'),
  });
  assert.equal(result.status, 5);
  assert.deepEqual(fx.calls(), []);
});

test('an existing output directory stops the seam probe before any query', () => {
  const fx = fixture();
  const result = fx.run(PROBE, [fx.root, fx.probe, fx.probeSha]);
  assert.equal(result.status, 5);
  assert.deepEqual(fx.calls(), []);
});

test('a probe item still there afterwards is reported and left in place', () => {
  const fx = fixture();
  fx.reply(NOT_FOUND, found('kc'));
  const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, fx.probeSha]);
  assert.equal(result.status, 4);
  assert.equal(
    fx.calls().some(([command]) => command === 'delete-generic-password'),
    false,
  );
});

test('a cleanup check that is not an explicit item-not-found leaves cleanup unconfirmed with its output', () => {
  const fx = fixture();
  const refusal = REFUSALS['no user interaction allowed (-25308)'];
  fx.reply(NOT_FOUND, refusal);
  const out = join(fx.root, 'out');
  const result = fx.run(PROBE, [out, fx.probe, fx.probeSha]);
  assert.equal(result.status, 6);
  assert.equal(read(out, 'postcheck.stderr.txt'), refusal.stderr);
  assert.doesNotMatch(read(out, 'cleanup.txt'), /^confirmed-missing/);
});

test('the probe failure is passed on once cleanup is confirmed', () => {
  const fx = fixture();
  fx.reply(NOT_FOUND, NOT_FOUND);
  const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, fx.probeSha], { FAKE_PROBE_EXIT: '101' });
  assert.equal(result.status, 101);
});

test('a synthetic value in the probe output fails the redaction check', () => {
  const fx = fixture();
  fx.reply(NOT_FOUND, NOT_FOUND);
  const out = join(fx.root, 'out');
  const result = fx.run(PROBE, [out, fx.probe, fx.probeSha], { FAKE_PROBE_STDOUT: 'durio-synthetic-probe-value-1\n' });
  assert.equal(result.status, 8);
  assert.match(read(out, 'redaction.txt'), /probe\.stdout\.txt/);
});

// ── B：product-item.sh precheck | verify-created | delete <本轮目录> ──

const PRODUCT_ITEM = ['-s', 'app.durio.desktop.dev.model-service', '-a', 'durio-acceptance-69'];

test('the product item helper does nothing without authorization', () => {
  const fx = fixture();
  for (const command of ['precheck', 'verify-created', 'delete']) {
    const result = fx.run(PRODUCT, [command, join(fx.root, 'round')], { DURIO_KEYCHAIN_PROBE: '' });
    assert.equal(result.status, 2, command);
  }
  assert.deepEqual(fx.calls(), []);
});

test('precheck accepts only an explicit item-not-found in the login keychain and marks the round', () => {
  const fx = fixture();
  fx.reply(NOT_FOUND);
  const round = join(fx.root, 'round');
  const result = fx.run(PRODUCT, ['precheck', round]);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(fx.calls(), [['find-generic-password', ...PRODUCT_ITEM, fx.keychain]]);
  assert.match(read(round, 'precheck-missing'), /^\d{14}$/m);
});

test('precheck stops on an existing product item', () => {
  const fx = fixture();
  fx.reply(found(''));
  const round = join(fx.root, 'round');
  assert.equal(fx.run(PRODUCT, ['precheck', round]).status, 3);
  assert.equal(existsSync(join(round, 'precheck-missing')), false);
});

for (const [name, refusal] of Object.entries(REFUSALS)) {
  test(`a product precheck that ends in ${name} stops and keeps the security output`, () => {
    const fx = fixture();
    fx.reply(refusal);
    const round = join(fx.root, 'round');
    assert.equal(fx.run(PRODUCT, ['precheck', round]).status, 6);
    assert.equal(read(round, 'precheck.stderr.txt'), refusal.stderr);
    assert.equal(existsSync(join(round, 'precheck-missing')), false);
  });
}

/** 已做过前置检查（明确不存在）的本轮目录。 */
function afterPrecheck(fx, ...then) {
  fx.reply(NOT_FOUND, ...then);
  const round = join(fx.root, 'round');
  assert.equal(fx.run(PRODUCT, ['precheck', round]).status, 0);
  return round;
}

test('verify-created needs this round’s precheck', () => {
  const fx = fixture();
  const result = fx.run(PRODUCT, ['verify-created', join(fx.root, 'round')]);
  assert.equal(result.status, 9);
  assert.deepEqual(fx.calls(), []);
});

test('verify-created confirms an item in the login keychain created after the precheck', () => {
  const fx = fixture();
  const round = afterPrecheck(fx, found(fx.keychain));
  const result = fx.run(PRODUCT, ['verify-created', round]);
  assert.equal(result.status, 0, result.stderr);
  assert.ok(existsSync(join(round, 'created-confirmed')));
  assert.match(read(round, 'created.stdout.txt'), /"cdat"/);
  assert.deepEqual(fx.calls()[1], ['find-generic-password', ...PRODUCT_ITEM, fx.keychain]);
});

test('an item created before the precheck is not taken as this round’s', () => {
  const fx = fixture();
  const round = afterPrecheck(fx, found(fx.keychain, '20000101000000'));
  assert.equal(fx.run(PRODUCT, ['verify-created', round]).status, 7);
  assert.equal(existsSync(join(round, 'created-confirmed')), false);
});

test('an item reported from another keychain is not taken as this round’s', () => {
  const fx = fixture();
  const round = afterPrecheck(fx, found('/Library/Keychains/System.keychain'));
  assert.equal(fx.run(PRODUCT, ['verify-created', round]).status, 7);
});

test('an item that is still missing is not confirmed as created', () => {
  const fx = fixture();
  const round = afterPrecheck(fx, NOT_FOUND);
  assert.equal(fx.run(PRODUCT, ['verify-created', round]).status, 7);
});

test('a creation check that is refused stops and keeps the security output', () => {
  const fx = fixture();
  const refusal = REFUSALS['a cancelled prompt (-128)'];
  const round = afterPrecheck(fx, refusal);
  assert.equal(fx.run(PRODUCT, ['verify-created', round]).status, 6);
  assert.equal(read(round, 'created.stderr.txt'), refusal.stderr);
});

test('delete is refused until this round’s creation is confirmed', () => {
  const fx = fixture();
  const round = afterPrecheck(fx);
  assert.equal(fx.run(PRODUCT, ['delete', round]).status, 9);
  assert.equal(fx.calls().length, 1, 'only the precheck');
});

/** 已确认本轮新建的本轮目录。 */
function afterCreation(fx, ...then) {
  const round = afterPrecheck(fx, found(fx.keychain), ...then);
  assert.equal(fx.run(PRODUCT, ['verify-created', round]).status, 0);
  return round;
}

test('delete removes only the confirmed item in the login keychain and confirms it is gone', () => {
  const fx = fixture();
  const round = afterCreation(fx, { exit: 0, stdout: 'password has been deleted.\n' }, NOT_FOUND);
  const result = fx.run(PRODUCT, ['delete', round]);
  assert.equal(result.status, 0, result.stderr);
  assert.deepEqual(fx.calls().slice(2), [
    ['delete-generic-password', ...PRODUCT_ITEM, fx.keychain],
    ['find-generic-password', ...PRODUCT_ITEM, fx.keychain],
  ]);
  assert.ok(existsSync(join(round, 'cleanup-confirmed')));
});

for (const [name, refusal] of Object.entries(REFUSALS)) {
  test(`a delete that ends in ${name} stops without retrying and keeps the security output`, () => {
    const fx = fixture();
    const round = afterCreation(fx, refusal);
    assert.equal(fx.run(PRODUCT, ['delete', round]).status, 6);
    assert.equal(fx.calls().length, 3, 'one delete, no retry, no further query');
    assert.equal(read(round, 'delete.stderr.txt'), refusal.stderr);
    assert.equal(existsSync(join(round, 'cleanup-confirmed')), false);
  });
}

test('a product item still there after delete is reported', () => {
  const fx = fixture();
  const round = afterCreation(fx, { exit: 0 }, found(fx.keychain));
  assert.equal(fx.run(PRODUCT, ['delete', round]).status, 4);
  assert.equal(existsSync(join(round, 'cleanup-confirmed')), false);
});

test('a check after delete that is not an explicit item-not-found leaves cleanup unconfirmed', () => {
  const fx = fixture();
  const refusal = REFUSALS['an unknown status'];
  const round = afterCreation(fx, { exit: 0 }, refusal);
  assert.equal(fx.run(PRODUCT, ['delete', round]).status, 6);
  assert.equal(read(round, 'postcheck.stderr.txt'), refusal.stderr);
  assert.equal(existsSync(join(round, 'cleanup-confirmed')), false);
});

test('a confirmed cleanup is not repeated', () => {
  const fx = fixture();
  const round = afterCreation(fx, { exit: 0 }, NOT_FOUND);
  assert.equal(fx.run(PRODUCT, ['delete', round]).status, 0);
  assert.equal(fx.run(PRODUCT, ['delete', round]).status, 9);
  assert.equal(fx.calls().length, 4);
});

// ── 两个脚本都由 shebang 的 /bin/sh（macOS 上为 bash 3.2）解释。UTF-8 locale 下，紧跟变量名的全角标点
// 首字节会被并入变量名，`set -u` 随即报 unbound variable（真实执行 B 第 2 步因此停止）。下面在 C 与 UTF-8
// 两种 locale 下，走一遍每条「全角标点紧邻变量」的输出路径，退出码须与计划表一致；前置步骤仍在默认
// locale 下完成，只有被测的那一步换 locale。──

test('both helpers are interpreted by /bin/sh', () => {
  for (const script of [PROBE, PRODUCT]) assert.equal(read(script).split('\n')[0], '#!/bin/sh');
});

const LOCALES = {
  'the C locale': { LANG: 'C' },
  'a UTF-8 locale': { LANG: 'en_US.UTF-8' },
};
const PRODUCT_NAME = 'app.durio.desktop.dev.model-service / durio-acceptance-69';

for (const [locale, env] of Object.entries(LOCALES)) {
  test(`in ${locale} a product precheck that finds nothing exits 0 and names the item and the login keychain`, () => {
    const fx = fixture();
    fx.reply(NOT_FOUND);
    const result = fx.run(PRODUCT, ['precheck', join(fx.root, 'round')], env);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, `明确不存在：${PRODUCT_NAME}（${fx.keychain}）\n`);
  });

  test(`in ${locale} a product precheck without the login keychain file exits 5 and names the path`, () => {
    const fx = fixture();
    const keychain = join(fx.root, 'nowhere.keychain-db');
    const result = fx.run(PRODUCT, ['precheck', join(fx.root, 'round')], { ...env, DURIO_LOGIN_KEYCHAIN: keychain });
    assert.equal(result.status, 5);
    assert.equal(result.stderr, `登录钥匙串文件不存在：${keychain}\n`);
  });

  test(`in ${locale} verify-created without this round’s precheck exits 9 and names the marker`, () => {
    const fx = fixture();
    const result = fx.run(PRODUCT, ['verify-created', join(fx.root, 'round')], env);
    assert.equal(result.status, 9);
    assert.equal(result.stderr, '缺少本轮标记 precheck-missing：不操作\n');
  });

  test(`in ${locale} verify-created exits 0 and names the item and its creation time`, () => {
    const fx = fixture();
    const round = afterPrecheck(fx, found(fx.keychain));
    const result = fx.run(PRODUCT, ['verify-created', round], env);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, `已确认本轮新建：${PRODUCT_NAME}（创建于 20991231235959Z）\n`);
  });

  test(`in ${locale} an item created before the precheck exits 7 and names its creation time`, () => {
    const fx = fixture();
    const round = afterPrecheck(fx, found(fx.keychain, '20000101000000'));
    const result = fx.run(PRODUCT, ['verify-created', round], env);
    assert.equal(result.status, 7);
    assert.equal(result.stderr, '创建时间（20000101000000）早于前置检查或无法读出：不当作本轮新建\n');
  });

  test(`in ${locale} delete exits 0 and names the item, and a second delete exits 9`, () => {
    const fx = fixture();
    const round = afterCreation(fx, { exit: 0 }, NOT_FOUND);
    const result = fx.run(PRODUCT, ['delete', round], env);
    assert.equal(result.status, 0, result.stderr);
    assert.equal(result.stdout, `已删除并确认不存在：${PRODUCT_NAME}\n`);
    assert.equal(fx.run(PRODUCT, ['delete', round], env).status, 9);
  });

  test(`in ${locale} the seam probe exits 0 after an explicit item-not-found before and after`, () => {
    const fx = fixture();
    fx.reply(NOT_FOUND, NOT_FOUND);
    const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, fx.probeSha], env);
    assert.equal(result.status, 0, result.stderr);
  });

  test(`in ${locale} the seam probe without the login keychain file exits 5 and names the path`, () => {
    const fx = fixture();
    const keychain = join(fx.root, 'nowhere.keychain-db');
    const result = fx.run(PROBE, [join(fx.root, 'out'), fx.probe, fx.probeSha], {
      ...env,
      DURIO_LOGIN_KEYCHAIN: keychain,
    });
    assert.equal(result.status, 5);
    assert.equal(result.stderr, `登录钥匙串文件不存在：${keychain}\n`);
  });
}

// ── 票 70：同一辅助脚本按 DURIO_ACCEPTANCE_ACCOUNT 指向票 70 的合成条目；只接受两张票各自的固定引用名。──

const T70_ITEM = ['-s', 'app.durio.desktop.dev.model-service', '-a', 'durio-acceptance-70'];
const T70 = { DURIO_ACCEPTANCE_ACCOUNT: 'durio-acceptance-70' };

test('the product item helper can be pointed at ticket 70’s item for the whole round', () => {
  const fx = fixture();
  fx.reply(NOT_FOUND, found(fx.keychain), { exit: 0 }, NOT_FOUND);
  const round = join(fx.root, 'round');
  const precheck = fx.run(PRODUCT, ['precheck', round], T70);
  assert.equal(precheck.status, 0, precheck.stderr);
  assert.equal(
    precheck.stdout,
    `明确不存在：app.durio.desktop.dev.model-service / durio-acceptance-70（${fx.keychain}）\n`,
  );
  assert.equal(fx.run(PRODUCT, ['verify-created', round], T70).status, 0);
  const deleted = fx.run(PRODUCT, ['delete', round], T70);
  assert.equal(deleted.status, 0, deleted.stderr);
  assert.deepEqual(fx.calls(), [
    ['find-generic-password', ...T70_ITEM, fx.keychain],
    ['find-generic-password', ...T70_ITEM, fx.keychain],
    ['delete-generic-password', ...T70_ITEM, fx.keychain],
    ['find-generic-password', ...T70_ITEM, fx.keychain],
  ]);
});

test('any other account is refused before the round starts or security runs', () => {
  for (const account of ['opendesign', 'durio-probe', 'durio-acceptance-76', 'durio-acceptance-70x', '']) {
    const fx = fixture();
    const round = join(fx.root, 'round');
    const result = fx.run(PRODUCT, ['precheck', round], { DURIO_ACCEPTANCE_ACCOUNT: account });
    assert.equal(result.status, 64, `${account}: ${result.stderr}`);
    assert.equal(existsSync(round), false, account);
    assert.deepEqual(fx.calls(), [], account);
  }
});
