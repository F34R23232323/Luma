// Only the generic offline page is cached. Never cache account HTML, API responses,
// images, thumbnails, capabilities or downloads; their authorization must stay live.
const CACHE = 'luma-offline-v1';
self.addEventListener('install', event => {
  event.waitUntil(caches.open(CACHE).then(cache => cache.add('/offline.html')).then(() => self.skipWaiting()));
});
self.addEventListener('activate', event => {
  event.waitUntil(caches.keys().then(keys => Promise.all(keys.filter(key => key.startsWith('luma-offline-') && key !== CACHE).map(key => caches.delete(key)))).then(() => self.clients.claim()));
});
self.addEventListener('fetch', event => {
  const url = new URL(event.request.url);
  if (event.request.mode !== 'navigate' || event.request.method !== 'GET' || url.origin !== self.location.origin) return;
  // A direct-media navigation must never receive HTML with a success status.
  if (/^\/(api|i|t|s|r|img|media)(\/|$)/.test(url.pathname)) return;
  event.respondWith(fetch(event.request).catch(async () => {
    const page = await caches.match('/offline.html', {cacheName: CACHE});
    return page || new Response('You are offline. Reconnect to open your library.', {status:503,headers:{'Content-Type':'text/plain','Cache-Control':'no-store'}});
  }));
});
