// Ticket #169 WebKit Acceptance Harness Entry:
// ES imports execute in declaration order, so ./bootstrap.js installs window.__TAURI_INTERNALS__
// BEFORE any product module evaluates. ZERO product markup is copied here.
import './bootstrap.js';

import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from '../../../apps/desktop/src/App.tsx';
import { initAppTheme } from '../../../apps/desktop/src/theme/theme.ts';
import '../../../apps/desktop/src/styles.css';

initAppTheme();

createRoot(document.getElementById('root')).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
