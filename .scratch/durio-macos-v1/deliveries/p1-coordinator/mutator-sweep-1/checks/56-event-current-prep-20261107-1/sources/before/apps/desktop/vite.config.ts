import tailwindcss from '@tailwindcss/vite';
import react from '@vitejs/plugin-react';
import { defineConfig } from 'vite';

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: 'safari17', outDir: 'dist' },
  // Monaco 的 worker 打包为同源 module worker（票 30：tauri:// 下可用，CSP 无需 blob:）。
  worker: { format: 'es' },
});
