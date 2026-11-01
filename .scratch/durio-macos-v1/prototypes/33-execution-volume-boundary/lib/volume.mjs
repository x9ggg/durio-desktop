// PROTOTYPE (ticket 33) — V2 execution volume: user-space sparse APFS bundle managed with hdiutil. Throwaway.
// Nothing here uses sudo; the image is created, attached at a user-owned mountpoint, verified and detached by the user id.
import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const run = (program, args, options = {}) => {
  const r = spawnSync(program, args, { encoding: 'utf8', timeout: 120000, ...options });
  return { program, args, status: r.status, signal: r.signal, error: r.error?.message ?? null, stdout: r.stdout ?? '', stderr: r.stderr ?? '' };
};
const plistToJson = (text) => {
  const r = spawnSync('/usr/bin/plutil', ['-convert', 'json', '-o', '-', '-'], { input: text, encoding: 'utf8' });
  return r.status === 0 ? JSON.parse(r.stdout) : null;
};

export function createSparseBundle({ file, sizeMB, volname }) {
  if (fs.existsSync(file)) return { created: false, file };
  const r = run('/usr/bin/hdiutil', ['create', '-size', `${sizeMB}m`, '-type', 'SPARSEBUNDLE', '-fs', 'APFS', '-volname', volname, file]);
  if (r.status !== 0) throw new Error(`hdiutil create failed: ${r.stderr}`);
  return { created: true, file, deprecationWarning: /deprecated/.test(r.stderr) ? r.stderr.trim() : null };
}

// Returns { device: "/dev/diskNsM" (APFS volume), whole: "/dev/diskN" (image), mountpoint, raw }
export function attach({ file, mountpoint, readonly = false, owners = true }) {
  fs.mkdirSync(mountpoint, { recursive: true });
  const args = ['attach', '-plist', '-nobrowse', '-owners', owners ? 'on' : 'off', '-mountpoint', mountpoint, ...(readonly ? ['-readonly'] : []), file];
  const r = run('/usr/bin/hdiutil', args);
  if (r.status !== 0) throw new Error(`hdiutil attach failed: ${r.stderr}`);
  const plist = plistToJson(r.stdout);
  const entities = plist?.['system-entities'] ?? [];
  const volume = entities.find((e) => e['mount-point']);
  const whole = entities.find((e) => /GUID_partition_scheme/.test(e['content-hint'] ?? '')) ?? entities[0];
  return { device: volume?.['dev-entry'], whole: whole?.['dev-entry'], mountpoint: volume?.['mount-point'], deprecationWarning: /deprecated/.test(r.stderr) ? r.stderr.trim() : null, entities };
}

export function attachNoMount({ file }) {
  const r = run('/usr/bin/hdiutil', ['attach', '-plist', '-nobrowse', '-nomount', file]);
  if (r.status !== 0) throw new Error(`hdiutil attach -nomount failed: ${r.stderr}`);
  const entities = plistToJson(r.stdout)?.['system-entities'] ?? [];
  const volume = entities.find((e) => /Apple_APFS|APFS/.test(e['content-hint'] ?? '') && /s\d+$/.test(e['dev-entry'] ?? '') && !/GUID/.test(e['content-hint'] ?? ''));
  const whole = entities.find((e) => /GUID_partition_scheme/.test(e['content-hint'] ?? '')) ?? entities[0];
  return { entities, whole: whole?.['dev-entry'], volume: entities.map((e) => e['dev-entry']).filter(Boolean).sort().at(-1) };
}

export function detach(target, { force = false } = {}) {
  const r = run('/usr/bin/hdiutil', ['detach', ...(force ? ['-force'] : []), target]);
  return { ok: r.status === 0, ...r };
}

export function isMounted(mountpoint) {
  const r = run('/sbin/mount', []);
  return r.stdout.split('\n').some((line) => line.includes(` on ${mountpoint} (`));
}

// statfs mount identity via the ad-hoc helper (Node's fs.statfs has no mount names or fsid).
export function identity(helper, p) {
  const r = run(helper, ['statfs', p]);
  if (r.status !== 0) return { error: r.stderr.trim() || r.stdout.trim() };
  const [mntfromname, mntonname, fstypename, fsid, flags] = r.stdout.trim().split('\t');
  return { mntfromname, mntonname, fstypename, fsid, flags: Number(flags) };
}

export function diskutilInfo(device) {
  const r = run('/usr/sbin/diskutil', ['info', '-plist', device]);
  const j = r.status === 0 ? plistToJson(r.stdout) : null;
  if (!j) return { error: r.stderr.trim() };
  return { VolumeUUID: j.VolumeUUID, VolumeName: j.VolumeName, FilesystemType: j.FilesystemType, MountPoint: j.MountPoint, Protocol: j.BusProtocol, DeviceNode: j.DeviceNode, TotalSize: j.TotalSize, OwnershipEnabled: j.VolumeAllocationBlockSize ? undefined : undefined, raw: { DiskUUID: j.DiskUUID, ParentWholeDisk: j.ParentWholeDisk, Writable: j.Writable, WritableVolume: j.WritableVolume } };
}

// Same-filesystem test by mount identity, not st_dev (st_dev does not separate system and data volumes in one container).
export function sameFilesystem(helper, a, b) {
  const ia = identity(helper, a), ib = identity(helper, b);
  return { same: !ia.error && !ib.error && ia.fsid === ib.fsid && ia.mntfromname === ib.mntfromname, a: ia, b: ib };
}

// Consistency check while unmounted: fsck_apfs -n on the attached-but-unmounted device, as the user (may be refused: recorded, not hidden).
export function verifyImage({ file }) {
  const att = attachNoMount({ file });
  const out = { whole: att.whole, volume: att.volume, fsck: null, diskutilVerify: null };
  try {
    out.fsck = run('/sbin/fsck_apfs', ['-n', att.volume]);
    out.diskutilVerify = run('/usr/sbin/diskutil', ['verifyVolume', att.volume]);
  } finally {
    out.detach = detach(att.whole);
  }
  return out;
}

export function bundleStats(file) {
  const bands = fs.existsSync(path.join(file, 'bands')) ? fs.readdirSync(path.join(file, 'bands')).length : null;
  const du = run('/usr/bin/du', ['-sk', file]);
  return { bands, kilobytes: Number(du.stdout.split('\t')[0]) || null };
}
