# Community and collection links

Comments, public Explore and guest uploads are disabled by default. Administrators enable them in Administration → Governance. Request links are enabled by default but require a signed-in owner with upload and share permissions.

## Comments and Explore

Comments additionally require the image owner's explicit opt-in in the viewer. Reading comments requires the same access as viewing that image, including share and album grants. Posting requires a verified signed-in account. Text is displayed literally; HTML is never rendered. Authors can remove their comments. Image owners and moderators must supply a reason when removing someone else's comment; removals are audited. Posting is limited to 10 comments per minute and 1,000 comments per image.

A public image appears in Explore only when its owner separately enables “Include in public Explore.” Changing its visibility to private or unlisted clears this consent. Expired, trashed, blocked images and images of suspended owners are excluded. Explore search matches titles and tags. Disabling Explore immediately removes the public listing endpoint.

## Collect images privately

Upload requests create an expiring, revocable link with optional destination folder and explicit file count, individual size and total size budgets. The secret is in the URL fragment and is sent in `X-Luma-Request-Key`, not as a query parameter. Treat the entire link as a credential. Owners can retrieve the link again; it is encrypted at rest and omitted from account exports.

Received images are always private, with camera metadata stripped, regardless of folder defaults. Senders receive a success receipt and filename; they cannot list received images or obtain their IDs or image URLs. The collection consumes its owner's quota. Admission checks and counters commit together, including during concurrent uploads or revocation. Malformed images do not consume the collection's file budget. Total size counts normalized stored bytes. Revoking a link does not delete previously received images.

Creation allows up to 20 active requests per account, 500 images per request, 5 GiB total and 30 days. Public requests are limited to 60 attempts per client per hour. Clients may select ten files at a time; the form uploads them sequentially.

## Temporary guest uploads

An administrator must select an active, verified upload-capable account to own guest images. Its quota and bandwidth limits apply. Guest uploads are unlisted, expire after 24 hours, strip camera metadata, and never opt into comments or Explore. The default size limit is 5 MiB and the default daily instance budget is 100 images, bounded by the operator's upload limit. Limits additionally allow three attempts per client per hour and 60 attempts per instance per hour. Invalid attempts count against these rate limits.

The guest receives working direct/viewer links and a one-time deletion key. The browser can download a deletion receipt; the key is not automatically persisted. Deletion uses `X-Luma-Delete-Key`; only its hash is stored. Keep the receipt private. Loss of the receipt does not prevent the normal 24-hour expiration. Expired objects follow configured trash retention before physical garbage collection.

Public upload forms require a same-origin request. Anonymous rate keys use a daily keyed digest of the trusted client address; raw IP addresses are not stored by these features. Configure exact trusted proxy ranges before relying on per-client limits behind a proxy.

## Optional PWA

Appearance → Offline & installation enables the service worker on this device. It requires HTTPS or localhost. The only offline cache entry is a generic offline page. Authenticated HTML, image bytes, thumbnails, API responses, collection secrets and account data are never added to that cache. Media requests do not receive an HTML offline fallback. Disabling the option unregisters Luma's worker and removes its offline cache.

Installation availability depends on the browser. The install action uses the browser's native install prompt when available; otherwise use the browser's install menu. Browser tests verify the worker's offline navigation and cache boundaries; native OS installation still requires a device check.

See [API reference](API-REFERENCE.md) for the full contracts and [integrations](INTEGRATIONS.md) for notifications, preferences and signed webhooks.
