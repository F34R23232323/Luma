import { defineConfig } from '@playwright/test';
import base from './playwright.config';
export default defineConfig({
  ...base,
  testMatch: 'documentation.capture.ts',
  timeout: 240000,
  use: {
    ...base.use,
    baseURL: 'http://127.0.0.1:5175',
    viewport: { width: 1440, height: 960 },
    trace: 'off',
    screenshot: 'off',
    reducedMotion: 'reduce'
  },
  webServer: [
    { command: 'node tests/docs-preview-server.mjs', port: 18081 },
    {
      command: 'node node_modules/vite/bin/vite.js --host 127.0.0.1 --port 5175',
      url: 'http://127.0.0.1:5175',
      env: { API_URL: 'http://127.0.0.1:18081' }
    }
  ]
});
