# Analytics and dashboard

The Dashboard and Analytics pages use `/api/v1/analytics`. They provide current inventory, upload activity, image requests, viewer visits, explicit download requests, bandwidth, sources, popular images/folders, cache and transformation activity, audience distributions and a country map. Widgets can be hidden and reordered; layout preferences persist in the account. CSV export contains the selected report's actual time buckets.

Reports accept `days=1..365`, `bucket=hour|day|week|month`, `folder`, `image`, `country`, and `exclude_bots`. Hourly reports are limited to seven days. Folder scope includes descendants. Ordinary accounts can inspect only their own records. `global=true` and an alternate `owner` require `admin:analytics`; personal API tokens also require `stats:read`. An analytics permission does not grant access to another account's private image pixels.

## What the numbers mean

- Image requests include original, transformed, thumbnail, download and conditional responses. They are HTTP responses, not verified human views. HEAD and 304 responses transfer zero image body bytes. Bandwidth measures encoded image bodies; it excludes protocol overhead and does not establish that a client saved the image.
- Viewer visits are explicit events from an opened, authorized viewer. Unique viewer-days count distinct daily visitor estimates among non-bot viewer visits. They are not a count of distinct people across the selected period.
- Bot classification uses user-agent heuristics. It misses disguised bots and can classify automated browsers as bots. The filter removes classified automated traffic from delivery statistics.
- A cache hit means a server transformation cache hit; misses mean a generated variant. Browser conditional responses and original deliveries have separate categories. Processing duration includes the handler's response preparation, not transfer completion.
- Current and previous periods have equal lengths. Missing buckets are zero; traffic before collection began is not reconstructed. The page shows the first available observation and retention policy.
- Inventory describes current account/folder membership. Country, bot and date filters apply to traffic, not current stored images. Delivery records retain the folder at request time, so moving an image does not rewrite its history.
- Storage growth uses real worker samples, at most one updated sample per account per UTC day. Samples include originals, retained versions and trash; they are not bucket or cache billing. Folder/image reports omit account-wide storage history. A missing day is not an invented estimate.

## Privacy and configuration

`config/analytics.toml` is operator-owned. Copy the example to use it. Environment variables override the corresponding file values. `ANALYTICS_ENABLED=false` is a hard collection disable; the administrator's database-backed Analytics switch cannot override it. `ANALYTICS_RETENTION_DAYS` controls detailed delivery, activity and storage-sample retention (1–365 days). Aggregate image counters remain with the image. Existing history remains visible when collection is disabled until retention removes it.

The bounded background collector keeps delivery independent of database inserts. It buffers at most 2,048 observations and writes batches of at most 64. Queue exhaustion or persistence failure drops observations instead of delaying image delivery; reports are best-effort operational statistics, not billing records.

Raw IPs, full user agents and full referring URLs are not stored in delivery analytics. Visitor estimates use HMAC-SHA256 with the instance's private `auth-key` and UTC date, plus a coarse browser/OS/device class. With anonymization enabled (default), IPv4 addresses are masked to /24 and IPv6 to /48 before hashing. Disabling `ANALYTICS_ANONYMIZE` uses the full address only as the in-memory HMAC input; it still does not store that address. Estimates can merge people using the same network and change daily. Keep `auth-key` in private backups; account exports omit visitor hashes.

Referrer collection can be disabled in the file and admin policy. Only the parsed hostname is retained, never URL credentials, path, query or fragment. Geography is disabled by default and requires both an administrator opt-in and an operator-supplied local MaxMind country database. No IP address is sent to an external geolocation service.

Mount a licensed country database read-only, set `GEOIP_DATABASE` to its container path, and make it readable by API UID **10001**, with searchable parent directories. An unreadable or invalid explicitly configured database fails startup. Unset `GEOIP_DATABASE` to operate without country lookup. The synthetic database in `tests/` is only a test fixture and must never be used as real geolocation data.

Forwarded client addresses are ignored unless the direct peer belongs to `TRUSTED_PROXIES`. Supply only the exact proxy addresses or CIDRs you operate; the backend walks the validated chain from right to left and stops at the first untrusted hop. The Node frontend appends its actual incoming peer. Trust each necessary internal proxy hop and configure your public reverse proxy to sanitize incoming forwarding headers. These settings affect analytics, not account authorization. Never trust arbitrary internet ranges; /0 is rejected.

## Verification

`tests/analytics.py` checks real delivery bytes, HEAD/304 accounting, cache hit/miss behavior, viewer estimates, bot classification, permission isolation, token scope, period comparisons, collection switches, referrer privacy, historical folders, actual worker samples, country lookup and credential-free account exports. `web/tests/analytics.spec.ts` exercises report filters, country selection, CSV downloads and persisted widget layouts in Chromium. See TESTING.md for the current results.
