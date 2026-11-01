import { test } from 'node:test';
import assert from 'node:assert/strict';
import { classifyAddress, decideAddress, decideTarget } from './net.mjs';

const table = [
  ['93.184.216.34', 'public'], ['8.8.8.8', 'public'],
  ['127.0.0.1', 'loopback'], ['127.0.0.2', 'loopback'], ['10.1.2.3', 'private'], ['172.16.5.5', 'private'], ['172.32.0.1', 'public'],
  ['192.168.100.1', 'private'], ['100.64.0.1', 'cgnat'], ['100.127.255.255', 'cgnat'], ['100.128.0.1', 'public'],
  ['169.254.169.254', 'link-local'], ['224.0.0.251', 'multicast'], ['255.255.255.255', 'broadcast'], ['0.0.0.0', 'unspecified'],
  ['198.18.0.33', 'benchmark'], ['192.0.2.1', 'reserved'],
  ['::1', 'loopback'], ['::', 'unspecified'], ['fe80::1', 'link-local'], ['fe80::1%en0', 'link-local'], ['fd08:7706:437e:4850::1', 'ula'],
  ['ff02::1', 'multicast'], ['2606:4700::1111', 'public'], ['::ffff:127.0.0.1', 'loopback'], ['::ffff:10.0.0.1', 'private'], ['::ffff:8.8.8.8', 'public'],
  ['64:ff9b::7f00:1', 'loopback'], ['64:ff9b::c0a8:1', 'private'], ['2002:c0a8:0001::1', 'private'], ['2002:0808:0808::1', 'public'],
  ['::7f00:1', 'loopback'], ['fec0::1', 'site-local'], ['2001:db8::1', 'reserved'], ['100::1', 'reserved'],
];
for (const [ip, kind] of table) test(`classify ${ip} -> ${kind}`, () => assert.equal(classifyAddress(ip).kind, kind));

test('policy: only public/benchmark allowed', () => {
  assert.equal(decideAddress('93.184.216.34').allow, true);
  assert.equal(decideAddress('198.18.0.33').allow, true);
  for (const ip of ['127.0.0.1', '::1', '10.0.0.1', '192.168.1.1', '100.64.1.1', '169.254.1.1', 'fe80::1', 'fd00::1', 'ff02::1', '::ffff:127.0.0.1', '64:ff9b::7f00:1'])
    assert.equal(decideAddress(ip).allow, false, ip);
});

test('decideTarget: literal IP needs no DNS; name resolving to any private addr is denied; revoked grant denies', async () => {
  const resolve = async (h) => ({ 'good.example': ['93.184.216.34'], 'mixed.example': ['93.184.216.34', '10.0.0.5'], 'nip': ['127.0.0.1'], 'v6': ['2606:4700::1111'] }[h] ?? []);
  assert.equal((await decideTarget('93.184.216.34', 443, {}, resolve)).allow, true);
  assert.equal((await decideTarget('[::1]', 443, {}, resolve)).allow, false);
  assert.equal((await decideTarget('good.example', 443, {}, resolve)).allow, true);
  const mixed = await decideTarget('mixed.example', 443, {}, resolve);
  assert.equal(mixed.allow, false); assert.equal(mixed.denied, '10.0.0.5');
  assert.equal((await decideTarget('nip', 80, {}, resolve)).allow, false);
  assert.equal((await decideTarget('nowhere', 80, {}, resolve)).reason, 'dns-empty');
  assert.equal((await decideTarget('good.example', 443, { revoked: true }, resolve)).reason, 'revoked');
});
