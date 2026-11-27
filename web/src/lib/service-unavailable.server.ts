// This standalone response remains available when the API cannot load branding
// or validate the application host. It contains no user data or client scripts.
export function unavailableResponse() {
  return new Response(
    `<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta name="robots" content="noindex"><title>Temporarily unavailable · Luma</title><style>body{margin:0;background:#0d0e12;color:#eeedf4;font-family:system-ui,sans-serif;min-height:100dvh;display:grid;place-items:center}main{max-width:470px;text-align:center;padding:30px}svg{width:240px;color:#b7a1ff}small{display:block;color:#b7a1ff;font-size:10px;letter-spacing:2px;margin-top:24px}h1{font-size:34px;letter-spacing:-1px;font-weight:550}p{font-size:14px;line-height:1.8;color:#9696a6}a{display:inline-block;background:#b7a1ff;color:#1b1429;padding:13px 22px;border-radius:9px;text-decoration:none;font-size:13px;margin-top:18px}a:focus-visible{outline:2px solid white;outline-offset:5px}.light{animation:pulse 3s ease-in-out infinite}@keyframes pulse{50%{opacity:.3}}@media(prefers-reduced-motion:reduce){.light{animation:none}}</style></head><body><main><svg viewBox="0 0 260 180" fill="none" aria-hidden="true"><ellipse cx="130" cy="158" rx="75" ry="8" fill="currentColor" opacity=".05"/><g stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M72 133h116M83 133l23-90h48l23 90M99 73h62m-69 28h77" opacity=".6"/><path d="m109 52 38 38m-46-10 38 38m-35 4 12 11m35-81 16 16"/><circle class="light" cx="130" cy="24" r="6" fill="currentColor"/></g></svg><small>TEMPORARILY UNAVAILABLE</small><h1>A little time to refocus.</h1><p>The image service is undergoing maintenance or is temporarily unavailable. Please try again shortly.</p><a href="/">Try again</a></main></body></html>`,
    {
      status: 503,
      headers: {
        'Content-Type': 'text/html; charset=utf-8',
        'Cache-Control': 'no-store',
        'Retry-After': '30',
        'X-Content-Type-Options': 'nosniff',
        'X-Frame-Options': 'DENY',
        'Referrer-Policy': 'no-referrer',
        'Content-Security-Policy':
          "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
      }
    }
  );
}
