import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import { App } from './App.tsx';
import { initAppTheme } from './theme/theme.ts';
import './styles.css';

// 首绘之前同步写入 data-theme 与监听系统配色变化，杜绝闪烁且不向 index.html 注入内联脚本（遵守 script-src 'self' CSP）。
initAppTheme();

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
