import { defineConfig } from '@playwright/test';
import base from './playwright.config';

export default defineConfig({
  ...base,
  testMatch: ['ui-regressions.spec.ts', 'compressor-regressions.spec.ts', 'files-regressions.spec.ts', 'video-regressions.spec.ts'],
  use: { ...base.use, baseURL: 'http://127.0.0.1:5175', hasTouch: true },
  webServer: [
    { command: 'node tests/ui-preview-server.mjs', port: 18081 },
    {
      command: 'node node_modules/vite/bin/vite.js --host 127.0.0.1 --port 5175',
      url: 'http://127.0.0.1:5175',
      env: { API_URL: 'http://127.0.0.1:18081' }
    }
  ]
});
