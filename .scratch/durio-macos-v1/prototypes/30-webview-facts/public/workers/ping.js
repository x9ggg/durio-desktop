// classic- and module-compatible (no imports). `importScripts` exists in both kinds of worker;
// calling it with no arguments is a no-op in a classic worker and throws in a module worker.
function kind() {
  try {
    importScripts();
    return 'classic';
  } catch (e) {
    return `module (importScripts() threw ${e.name})`;
  }
}
self.onmessage = (e) => {
  self.postMessage({ pong: e.data, kind: kind(), href: self.location.href, origin: self.location.origin });
};
