import { sveltekit } from '@sveltejs/kit/vite';
import adapter from '@sveltejs/adapter-node';
import { defineConfig } from 'vite';
export default defineConfig({
  plugins: [
    sveltekit({
      adapter: adapter(),
      // Axum enforces Origin for every cookie-authenticated write. ShareX bearer uploads
      // have no browser Origin; this app has no Svelte form actions or remote functions.
      csrf: { trustedOrigins: ['*'] },
      csp: {
        mode: 'auto',
        directives: {
          'default-src': ['self'],
          'script-src': ['self'],
          'style-src': ['self', 'unsafe-inline'],
          'img-src': ['self', 'data:', 'blob:'],
          'media-src': ['self', 'blob:'],
          'font-src': ['self'],
          'connect-src': ['self'],
          'frame-ancestors': ['none'],
          'object-src': ['none'],
          'base-uri': ['self']
        }
      }
    })
  ],
  server: {
    allowedHosts: true,
    proxy: Object.fromEntries(
      ['/api', '/i/', '/t/'].map((p) => [
        p,
        { target: process.env.API_URL || 'http://localhost:8080', changeOrigin: false }
      ])
    )
  }
});
