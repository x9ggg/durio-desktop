// 仅预加载到本次自建 Node：原入口和协议保持原样；文件协作退出，不发送 OS 信号。
const fs = require('node:fs');
const release = @@RELEASE@@;
const identity = @@IDENTITY@@;
const exitProof = @@EXIT_PROOF@@;
const expired = @@EXPIRED@@;
let reason = 'ordinary';
fs.writeFileSync(identity, JSON.stringify({ pid: process.pid, ppid: process.ppid, cwd: process.cwd(), execPath: process.execPath }));
process.on('exit', (code) => {
  try { fs.writeFileSync(exitProof, JSON.stringify({ pid: process.pid, code, reason })); } catch {}
});
setInterval(() => {
  if (fs.existsSync(release)) {
    reason = 'released';
    process.exit(0);
  }
}, 20).unref();
setTimeout(() => {
  reason = 'expired';
  try { fs.writeFileSync(expired, 'fixture lifetime exceeded'); } catch {}
  process.exit(91);
}, 60000).unref();
