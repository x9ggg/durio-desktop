// module worker with a static import: tests module-graph resolution under the page origin
import { tag } from './ping-lib.js';
self.onmessage = (e) => {
  self.postMessage({ pong: e.data, kind: 'module+static-import', tag, href: self.location.href });
};
