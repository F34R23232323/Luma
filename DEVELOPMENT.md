# Luma development checklist

This file records the implementation plan and its verification history. The final release checkpoint supersedes earlier progress notes; FEATURES.md and TESTING.md preserve deployment/manual limits.

## Design system

Original Luma identity. Ink #0b0c10, elevated surfaces #14151c, separators #262731, violet #b7a1ff, primary text #f2f1f7, secondary #9999aa. Locally hosted Inter. SVG line icons. 8px spacing rhythm; 12–16px radii; restrained ambient violet light. Image-first library and a two-column viewer. Keyboard focus, reduced motion, responsive mobile navigation.

## Implementation plan

1. [x] Architecture, strict TypeScript and shared visual primitives.
2. [x] PostgreSQL migrations, secure bootstrap/login, sessions and storage abstraction.
3. [x] Bounded uploads, signature validation, immutable media IDs and direct delivery.
4. [x] Searchable library, folders, collections, favourites and trash.
5. [x] ShareX profile routing, token rotation/revocation and SXCU export.
6. [x] Viewer, cached transformations, GIF conversion and format-aware delivery.
7. [x] Browser editor, sharing and expiration/revocation.
8. [x] Database-backed statistics, activity, account settings and operational health.
9. [x] Docker deployment, configuration, backup/restore and API documentation.
10. [x] Rust checks, Svelte type check/build, API integration tests and browser QA.

## Initial checkpoint on 2026-11-27 (superseded by later checkpoints)

- Rust release compilation and 4 unit tests passed.
- SvelteKit 3.4.1 migration completed; strict checking reports 0 errors and 0 warnings; production Docker build passed.
- 11 real HTTP integration tests and 6 Chromium Playwright workflows passed against a separate deployment.
- Local backup restored into a fresh deployment; image metadata and authenticated object bytes matched. Restore into an initialized database was refused.
- Full npm dependency audit reports 0 known vulnerabilities. This does not cover Rust dependencies or replace an independent security audit.
- Desktop library, viewer and mobile screenshots inspected; no page errors or horizontal overflow in the capture run.

The checked items describe this initial implementation, not every subfeature in the original brief. See docs/TESTING.md for reproducible validation and docs/FEATURES.md for the remaining backlog.

## Release boundary

## Completion work resumed 2026-11-27

The user requested completion of the entire remaining brief. The following work stays open until its implementation and meaningful verification are complete. Preserve existing data and direct URLs throughout.

- [x] Account lifecycle: registration modes/invitations/approval, username login, verification/recovery, profile, export/deletion, login history and trusted devices.
- [x] Strong authentication: TOTP/recovery codes, passkeys, OIDC, scoped expiring/rate-limited API tokens, custom roles and permissions.
- [x] Upload pipeline: bounded streaming, resumable chunks/pause, URL fetch with SSRF defense, folder and limited ZIP import, queue speed/ETA/retry/concurrency/defaults.
- [x] ShareX: MIME/name/explicit metadata routing, filename/format/compression/duplicate defaults, domain and URL selection, webhooks.
- [x] Library: full sorting/filtering, saved/recent searches, adjustable/virtualized gallery, ratings/pins/tags/palettes/duplicates and optional OCR/perceptual search.
- [x] Folders/collections: metadata/covers/icons/pins/defaults/retention/permissions, smart collections, public/password albums, ZIP downloads.
- [x] Viewer/editor: touch gestures, slideshow, clipboard pixels, metadata, comparison, crop/resize/shapes/effects/layers, image versions.
- [x] Image processing: full transform controls, format handling/animation, GIF dithering, output estimates, configurable processing/cache limits.
- [x] Sharing/domains: password/user restrictions, view/download limits, original/transform controls, aliases/short links, verified domains, responsive markup/QR.
- [x] Analytics/dashboard: scoped statistics, period comparisons/widgets, privacy-preserving visitor/bot/referrer/device/country data, geographic map, request/cache/transform metrics.
- [x] Administration: roles/moderation/reports, quotas/limits/cache/jobs/logs, announcements/maintenance/registration/feature controls and audit events. Community/guest switches follow their implementations below.
- [x] Integrations/community: API explorer/SDK examples, safe durable webhooks, optional comments/explore, notification centre/preferences, guest/request uploads and PWA.
- [x] Storage/operations: integrity/orphan/migration tools, remote backup, live MinIO check, optional scanner, scheduled backups and retention.
- [x] Branding/setup: all themes/visual preferences/brand content, ten-step setup and unattended initialization, explicit config ownership.
- [x] Final quality: meaningful tests for additions, browser/responsive/accessibility review, dependency scans/CI, deployment/restore checks, refreshed documentation and source archive.

External-client and deployment-specific verification must be recorded honestly. The brief explicitly permits documenting manual tests that this environment cannot perform; do not describe those as passed.

See docs/FEATURES.md for an honest feature-by-feature implementation status. No unimplemented control should appear to work. Deployment readiness requires the automated validation recorded in TESTING.md plus the listed operator-specific checks. Intentional format/resource limits remain explicit in FEATURES.md.

## Reference research

- Slink project overview: https://github.com/andrii-kryvoviaz/slink (inspiration only; no source copied).
- ShareX specification: https://getsharex.com/docs/custom-uploader.html (POST, MultipartFormData, FileFormName, JSON response expressions).
- Supplied screenshot: large preview, metadata overlay, resizing/filter controls and sharing panel.

## Completion verification checkpoint

- Account API checks: 6 passed (TOTP replay/recovery, scoped tokens, email/approval, password recovery, invitations/roles, export/deletion).
- Upload API checks: 8 passed (resumption/ownership/CSRF/idempotency, cancellation/reservations, conversion/duplicates, private URL denial, ZIP safety/imports, file fingerprints, trusted devices).
- Advanced ShareX API checks: 3 passed using actual exported SXCU endpoints, including MIME and explicit metadata routing, wildcard precedence, token rotation, output/size/duplicate policies and live changes.
- Browser regression: 11 passed, including real Chromium passkey authentication, OIDC good/bad nonce, two-factor recovery login, large-file pause/resume across a page refresh, partial custom roles and the original six workflows.
- Corrected the Node adapter's 512 KB default request limit to 22 MB so the documented 20 MB uploads and 1 MB chunks reach the API.
- Current additions are deployed only to the isolated `luma-test` stack. The main library and previous source archive remain untouched until final release verification.
- The positive remote-URL import check could not reach Unsplash through this environment's restricted direct egress. Private-address rejection passed. Do not claim a public remote import passed.
- Library/metadata checks: 5 passed, including nested-tag cascade changes, private EXIF retention, baked orientation, image palettes/similarity, merged preferences and local OCR. Eight Rust tests pass.
- The 11 previous browser workflows pass with the library changes. A new saved-view/rating/avatar workflow also passes; desktop/mobile screenshots caught and fixed an invalid dropdown background-repeat declaration.
- Folder backend checks: 4 passed (metadata/inheritance/override/cycles, inherited member access and immediate cache revocation, dynamic smart collections/intersecting filters, real owner-only ZIP files). Latest folder UI and rolling-date/ZIP path additions are being verified.
- Workspace disk exhaustion was resolved by deleting unused build layers and dangling images. Active services, databases and object volumes were preserved.
- Test cleanup now uses the actual account-deletion confirmation contract. Previous test-only fixtures that used the wrong field were not deleted; never apply fixture cleanup to the main stack.

- Folder UI workflow passed: metadata, cover selection, pinned folders, defaults, ZIP download, smart collection creation and mobile layout. The real retention worker passed on an isolated backdated image; rolling-date rules exclude older images.
- A full regression run overlapped a test API restart and failed during that outage; rerun on stable services passed 12 workflows and exposed a stale singular/plural text assertion in the folder test. The label and assertion are corrected and will be rechecked with the viewer build.
- Viewer gesture/slideshow/clipboard/comparison additions pass strict checks but are not yet browser-verified.

## Latest verified checkpoint

- Stable viewer build: all 14 Chromium workflows passed, including actual PNG clipboard readback, before/original comparison, two-image comparison, slideshow persistence, CDP pinch and swipe, folder defaults/covers/ZIP/smart collections, authentication and prior workflows.
- Latest API regression: baseline 11, accounts 6, uploads 10, ShareX 3 and library 5 passed. The added upload tests cover upload-only profile scopes and final routed-folder default inheritance. Folder/retention suite previously passed all 5. Eight Rust unit tests and strict frontend checks pass.
- Changes remain in the isolated test deployment. Main library and source archive have not been released.
- Editor operation layers, crop/resize/rotation/flips, brushes/shapes/text/highlights, regional blur/pixelation, permanent redaction, watermark/colour, undo/redo and before/after are wired and browser-verified. PNG/JPG/WebP exports save as separate uploads or versions.
- Versions: five API tests pass (original preservation, distinct cached bytes, inherited access/revocation before ETag, ZIP/JSON exports and quota enforcement). Desktop/mobile browser workflow passed, including focus containment and deleted version URL denial. All 15 browser workflows pass on the stable versions build.
- Processing: five pixel/animation/validation API checks pass, two real child-budget/cache-admission checks pass, and the new browser controls workflow passes. GIF/APNG/animated WebP preserve all frames through supported transformations; AVIF/HEIC/SVG use the permitted explicit rejection fallback. All 16 browser workflows pass. Full API regression passed 45 existing checks, plus five new processing checks and two real resource-limit/cache checks.
- Next active work: advanced share restrictions, public/password albums, aliases and verified delivery domains. Bulk conversions/compression/rename/private-metadata cleanup remain part of premium organization.

- Sharing and albums: all 18 Chromium workflows pass. Five sharing API checks and five album API checks passed, including passwords, counters, selected users, aliases, QR generation, dynamic membership, covers, pagination and immediate cache revocation. Desktop/mobile album screenshots inspected.
- Full API regression caught a thumbnail-worker query decoding error introduced when animation frame counts were added. The query is corrected from scalar to tuple decoding; the rebuilt worker and full API regression are being rechecked. Browser workflows alone did not detect this background-job regression.
- Active work: verified delivery domains and ShareX domain/URL selection. Remaining groups above stay open.

- Domains: five real DNS/HTTP API checks and the new Chromium workflow pass. The tests caught Node fetch replacing Host; the proxy now streams through Node HTTP with the original Host preserved, strips hop-by-hop headers and prevents Connection: Host from changing trust. Unknown/delivery hosts cannot reach account APIs or use cookies for private media. Live external TLS/DNS/CDN checks remain deployment-specific.
- Worker regression: scalar-to-tuple decoding fixed; all existing API suites passed after repair. Repeated registration tests now reset only their isolated Redis registration counters. OCR backfill tests allow up to two minutes for an existing queue. Account JSON export now includes owned profiles, shares, albums, tags, saved searches, memberships, permissions, API-token metadata and login history, with credentials excluded; account checks pass.
- New durable-worker test caught missing animated thumbnail enqueueing. That fix is building. Full 19-workflow browser regression is running against stable services before the worker rebuild is deployed.

- Stable domain/proxy frontend: all 19 Chromium workflows passed, including passkeys/OIDC, refresh-resumed uploads, clipboard pixels, layers/redaction/versions, transformations, sharing/albums, domain verification and real ShareX uploads. The worker animation fix compiled with nine Rust tests and has been exported back to source; the full API regression is now running after deployment.

- Final domain checkpoint: all 66 API checks passed across baseline, accounts, uploads, ShareX, library, spaces/retention, versions, transformations, sharing, albums, domains and the durable static/animated thumbnail worker. All 19 browser workflows passed on the streaming proxy build. Source export is `/tmp/luma-worker-animation-source`. Main deployment and release archive remain untouched.
- Active next group: richer dashboard and privacy-conscious analytics. `analytics.rs` and migration 0012 are initial work and are not yet wired or compiled.

## Analytics work in progress

- `analytics.rs`, `reports.rs`, migration 0012, processing cache-state results and media response observations are wired. Builds and eleven Rust tests pass. API/worker image b60e23e is deployed only to luma-test; formatted source export `/tmp/luma-analytics-source` was copied.
- Analytics collector uses a bounded 2,048-event queue, batches at most 64, daily HMAC estimates with optional network masking, no raw IP/complete user-agent/referrer path storage, trusted-proxy CIDR walking, bot/browser/OS/device classification and optional local MaxMind country lookup. SQL report supports owner/global/folder/image/country scopes, periods/comparisons and distributions.
- First HTTP report smoke check found separate date-trunc bind parameters in SELECT/GROUP BY. Source now reuses `$1`; the fix is not rebuilt yet. More integration testing is required, including collector inserts and legacy counters. Do not mark analytics complete.
- `CountryMap.svelte` compiles; Natural Earth country paths are in `world.json` with provenance in ASSETS.md. New policy toggles, viewer-visit POST hooks and proxy X-Forwarded-For append are source-only frontend changes. `Domains.svelte` mobile status polish is also source-only.
- The attempted full Analytics UI replacement patch was rejected atomically (delete/add same path). The old Analytics.svelte remains; no analytics-types.ts was created. Build a modular new dashboard/analytics UI next, including widget layout persistence, real charts/scopes/comparisons/map, recent/shared images, sources/storage/folder reports and quick actions.
- Daily storage samples, download-history UI, analytics integration/browser tests, documentation and final frontend deployment are still pending for this group.

- The modular dashboard is now implemented in Dashboard.svelte, ReportWidget.svelte, TrafficChart.svelte and CountryMap.svelte, and wired to Dashboard/Analytics navigation. Strict checks report zero errors/warnings; production frontend build succeeds. Widgets can be hidden/reordered and persisted, reports filter scopes/dates/bots/countries, real CSV exports and image drill-downs are wired. Storage snapshots, download history, viewer-visit ranking, notices and quick upload/library actions are present. Browser verification is next.
- Analytics API tests passed comparison buckets, collection controls, historical folder scope and real worker snapshots. They caught HEAD responses counting unsent bytes; that is corrected. The token fixture now supplies its required confirmation password. Country test DB is isolated to compose.test.yaml with explicit test network trust; production defaults remain without proxy trust or a country DB. Eight analytics API checks are now running on the corrected build.
- Latest API image 91bdc49 / frontend 02ca4cc9; source export `/tmp/luma-analytics-final-source` is being copied before deployment. Main deployment is still unchanged.
- The first deployment was blocked by the test country fixture's 0600 file / 0700 directory permissions. API UID 10001 could not read it. Public fixture permissions are corrected to 0644 / 0755; the test stack is healthy and the eight analytics checks are running. Reproduction and operator GeoIP permissions are documented in TESTING.md and ANALYTICS.md.
- Analytics checkpoint: all eight new API checks, 66 existing API checks, eleven Rust tests and all 20 Chromium workflows pass. Desktop/mobile screenshots reviewed; overlapping mobile filter fixed and rebuilt. Source matches exported API 91bdc49; deployed frontend e0d3d1b includes mobile polish/lifetime counts. Analytics docs and fixture startup instructions are present. Main stack/archive unchanged.
- Active work: administration/moderation. Migration 0014 and operations.rs add image blocking/reports, transactional audit events, operational logs, worker heartbeats, quotas/rates/bandwidth, jobs/cache/token controls and maintenance enforcement. First compile is running; not yet deployed or verified. Frontend and integration tests are next.
- Administration first build b5879e6: five of seven new API checks passed. The two failures were a test-token fixture missing expires_days and unmetered archive bandwidth; both are corrected in source. Tests now include nine cases, HEAD preview behavior, actor-deletion audit retention and API-rate recovery. Moderation immediately blocked originals/transforms/thumbnails/short links/shares/albums/owner previews/ZIP exports; ordinary owners could not undo the block.
- Source now adds migration 0015 transactionally auditing sensitive configuration tables, atomic share-counter/bandwidth reservation, inherited policy size/rate limits, account usage/report exports and archive/preview metering. This final backend is building; do not edit API files until `/tmp/luma-operations-final-source` has been exported/copied. Active chained build/deploy/test process session 29869, logs `/tmp/luma-operations-final-{api-build,export,deploy,integration}.log`.
- Frontend administration/report form is strict-check clean and built as 14526a1c. Operations browser workflow written but not run. The final backend chain will deploy this frontend. No browser tests during deployment or policy-mutating API suites.
- Repeated disk exhaustion came from Docker vfs cloning the Rust toolchain for COPY/WORKDIR layers. Dockerfile now uses a reusable api-toolchain stage and a read-only source bind mount for one checked build layer, while retaining source-checks exports. Old unused layers were pruned; live data preserved. This changed build layout is being verified.
- Initial Python, TypeScript, PowerShell and Flameshot integration clients are added under scripts/, but not yet integration-tested or documented. Continue the remaining integrations/community/storage/branding/setup/final quality groups after administration verification; the main stack and archive remain unchanged.
- Final administration backend 5a7e8b3 passes eleven Rust unit tests and all ten new API integration checks, including concurrent bandwidth admission, ZIP/HEAD accounting, policy enforcement, moderation through every delivery route, share counters unchanged on rejected deliveries and audit retention after actor deletion. Both migrations 0014/0015 applied. Formatted source exported/copied from `/tmp/luma-operations-final-source`; frontend 14526a1c is deployed on the test stack. Browser workflow is now running after client verification. Full existing API/browser regression remains pending.
- The Docker source-mount build succeeded, with about 5 GB free after deployment rather than exhausting the disk. Maintain the revised layout and prune unused regular build caches between repeated builds as needed.
- Administration Chromium workflow passed (13 seconds), including signed-in reporting, blocking/releasing an image, an audited private inspection, audit search, worker/job status and actual cache clearing. Desktop/mobile operations screenshots inspected. Both main port 3000 and isolated port 13001 return HTTP 200. Python and compiled TypeScript clients pass real upload/listing/scope-error checks; PowerShell and Flameshot require external client verification. Full 74-check existing API regression then 21-browser regression are running sequentially in session 57698; logs `/tmp/luma-operations-regression-*.log` and `/tmp/luma-operations-browser-regression.log`.
- The album pagination fixture imports 61 images and now correctly encounters the new default 60-image/minute account limit. Its fixture explicitly raises the test instance's upload allowance to 200 and restores it with addCleanup. All five album checks pass again. This was a test setup adjustment, not a production limit bypass. The remaining analytics/browser chain is now session 3088; source and services are stable.
- Administration final checkpoint: all 74 existing API checks passed, plus ten operations checks and one Python/TypeScript SDK check. Full browser run passed 20 and found a non-unique audit-text assertion in the new operations test because audit history correctly persists. The assertion now includes the fixture's image ID; the operations workflow passes again. All 21 workflows are verified on frontend 14526a1c/API 5a7e8b3. Main deployment/archive unchanged.

## Integrations active checkpoint

- Migration 0016 and integrations.rs implement encrypted generic/Discord endpoint settings, scoped webhook API, signed durable outbox jobs, retry/backoff/leases, bounded response reading, DNS-pinned public-address validation, no redirects/proxies, optional per-ShareX-profile filtering, notifications/preferences, transactional upload/share/delete/moderation events, daily quota warnings and real worker share-expiry events. Pending queues cap at 1,000 per endpoint with explicit dropped-event counts. They are not yet fully verified.
- Backend 59806cad compiled with eleven Rust tests. Formatted source exported/copied from `/tmp/luma-integrations-source`. It is deployed only to luma-test. Existing main service remains healthy on port 3000.
- compose.test.yaml now adds `hooks`, an internal-only 93.184.216.0/29 Docker network with receiver 93.184.216.2, exposing control port 127.0.0.1:18055. API/worker join default and hooks networks and explicitly enable test-only HTTP webhooks. Production defaults remain HTTPS-only and reject private destination addresses. Receiver implementation: tests/webhook-receiver.mjs; no external service receives test events.
- Six real webhook tests are running in exec session 50049, log `/tmp/luma-webhooks-integration.log`; one waits up to 95 seconds for the actual expiry worker. Do not restart the API/worker or run conflicting tests while it runs.
- Integrations.svelte and Notifications.svelte are wired into navigation and the top bar. SDK downloads copied under web/static/sdk. Strict frontend checks show zero errors/warnings. Frontend production build is running in session 67607, log `/tmp/luma-integrations-web-build.log`; not deployed yet. Browser webhook/notification tests are not written yet.
- Still needed for this group: fix any integration test issues, verify hooks/notifications UI, account exports of notifications and webhook metadata without credentials, endpoint queue/disable race review, API explorer/full documentation and SDK docs, then optional comments/explore, guest/request uploads and PWA. No placeholders should be shown for features not implemented.

## Next integration design (not yet implemented)

Build durable outgoing generic/Discord webhooks and notifications next. Store endpoint URLs and signing secrets encrypted with the persisted auth-key, expose only redacted host/metadata on reads, and generate a one-time signing secret. Restrict default delivery to HTTPS/443, validate every resolved address with existing public_ip, pin DNS, disable redirects/proxies, cap response reading and timeouts. Do not send credentials, capability tokens or full referrers in payloads. Discord messages must disable allowed mentions and must not make private images public.

Use a PostgreSQL outbox with stable delivery IDs, bounded retries/backoff, leases/SKIP LOCKED, last-status/error records and owner-authorized test/retry/disable/delete controls. Trigger supported events transactionally for uploads/deletions/share creation/expiration/moderation/quota warnings; support optional ShareX profile filtering via an image upload_profile_id. Do not make image delivery wait on outgoing network calls. Use a separate async worker task so slow endpoints do not block thumbnail jobs. Account export excludes webhook credentials.

For actual local delivery tests without weakening private-address rejection, consider a separate internal Docker test network with a narrow public-address subnet and a synthetic receiver at a static public IP, reachable only inside the test stack. Test-only HTTP allowance can be an explicit operator environment flag, false by default; keep production strict HTTPS. This design is not applied yet. Test HTTP payload signatures, retries and disabled endpoints, and continue rejecting loopback/private/redirect targets. Do not restart the test stack while the current full regression is running.

The other integration work remains: complete OpenAPI/API explorer and SDK docs, comments/explore with authorization, notification centre/preferences, guest/request uploads and PWA. Then storage/integrity/migration/remote backup/scanner/MinIO, branding/themes/setup, bulk operations/error pages/configurable CORS, and final verification/deployment/archive.

## Integrations verification update

- Fixed the isolated receiver's host control port by attaching its control binding to the default network while retaining the internal public-IP alias `receiver.public.test` for SSRF-safe outbound fixtures. All six initial real-delivery tests passed.
- Backend d2dd20ae adds migration 0017 to synchronize admission/disable, queue-bounded manual retries, and account exports of webhook/notification metadata without credentials. Eleven Rust tests and all seven webhook tests pass, including 1,000 pending-job admission and dropped counters. Formatted API source exported/copied from `/tmp/luma-integrations-final-source`; only luma-test deployed.
- `scripts/api-spec.py` generates all 146 API operations and 62 schemas from Axum routes and typed extractors, plus docs/API-REFERENCE.md. Flexible JSON bodies remain open-ended. `/api-docs` supports real same-origin JSON/multipart/binary requests, contract inspection, cURL examples, session or memory-only token auth and bounded response display. API.md/INTEGRATIONS.md document clients, credentials, event limits and manual client checks.
- The initial notification browser test found a real viewport bug: the sticky header's backdrop filter established a fixed-position containing block. Modal.svelte now portals dialogs to document.body. Corrected frontend 764c5433 is deployed only to test. Strict checks: 0 errors/warnings. API explorer browser workflow passes; integrations workflow is running in session 99805 (`/tmp/luma-integrations-final-browser.log`). Inspect screenshots and run the full browser regression after it passes. Do not restart services or run policy-mutating suites during browser checks.
- Regenerated spec includes a corrected full-replacement policy note after API build d2dd20ae; that documentation-only JSON update will be included in the next API build. `python scripts/api-spec.py --check` passes locally.
- Next work: optional comments/explore, guest/request collection links and PWA; then the remaining storage, branding/setup, bulk/error/CORS and final release groups. Main deployment and source archive remain unchanged.

- Mobile verification found the global top-bar rule hiding the notification bell. It now hides only non-notification utility buttons. Frontend b4438a8e built successfully, but disk exhaustion interrupted its deploy/test chain. Unused regular build layers and dangling images were pruned; 5.6 GB free, volumes preserved. Resume test-only deployment and full browser regression; no API restart/policy tests during it.
- Community work is source-only: migration 0018, community.rs, typed policy/scopes/routes, comments/explore opt-in fields, atomic collector/guest admission hooks in media ingestion, account exports and privacy-safe anonymous rate keys. Not compiled/deployed. Frontend and tests still needed. Existing browser regression must use stable API d2dd20ae while this source work continues.

- Integrations checkpoint: all 23 Chromium workflows pass on frontend b4438a8e/API d2dd20ae, including mobile bell visibility, portaled dialogs, real webhook test delivery/rotation/disable and notification preferences, and real API explorer read/write requests. Seven webhook API checks and eleven Rust tests pass. The prior 85 API checks remain to rerun with the next expanded regression.
- Community backend 10db0058 compiled and passed eleven Rust tests. Formatted source exported/copied from `/tmp/luma-community-source`. It is not deployed yet. Frontend comments/explore/collection/guest forms and policy controls are source-only and strict checks are running. Tests are next. Preserve the stable deployment until the new API tests are ready; no browser tests are currently running.

## Community completion checkpoint

- All 101 API checks and all 26 Chromium workflows pass on API 45468a59 / frontend 9cb09e50. This includes real webhook delivery, notification preferences, API explorer writes, opt-in public comments/Explore, private request collection, guest deletion and strict PWA offline cache boundaries. Both owner-lock concurrency regressions pass. Thirteen Rust tests pass in the subsequent storage build.
- Visual review caught the public collector counter inheriting absolute positioning from a gallery badge class. It now uses a distinct scoped class; this small source-only polish will be verified in the next frontend build.
- Storage is active: offline lease-guarded integrity/orphan/GC/copy/export/import commands, owner/none deduplication, optional fail-closed ClamAV INSTREAM scanner, v2 backup/restore with remote objects and auth-key, retention and systemd examples. First API build 61bbd1db compiles with thirteen tests, exported/copied from /tmp/luma-storage-source. A lease-connection watchdog was added afterward and awaits rebuilding. No storage feature is marked verified yet.
- Official MinIO Docker registries denied the release/current image and the binary distribution returned 410. The optional profile now builds pinned upstream source commit 9e49d5e7a648f00e26f2246f4dc28e6b07f8c84a (RELEASE.2025-10-15T17-29-55Z), isolated as its own AGPL-3.0 service. Build and live MinIO tests are in progress. Main deployment/archive unchanged.

## Storage and appearance checkpoint

- Current luma-test remains API 45468a59, frontend 4b9cec66. All 101 API checks and 26 previous browser workflows passed; the new appearance workflow and both community workflows pass on 4b9cec66. Nine themes, OS theme switching, spacing, motion intensity, transparency and background effects persist. The public collector badge positioning fix is verified visually on mobile.
- Storage backend 034c3722 passes thirteen Rust tests; formatted source export /tmp/luma-storage-final-source copied. It is used only by dedicated luma-storage-test/luma-restore-test. Full local integrity, conservative GC, actual MinIO migration, private authorization, deduplication-disabled writes, scanner protocol acceptance/rejection, remote-object backup, fresh local restore, encrypted request-link restoration and initialized-database refusal all passed in /tmp/luma-storage-diagnostic.log. MinIO image 83f02fd3 builds pinned source.
- Root cause of initial S3 403 was the environment injecting an HTTP proxy. Compose now explicitly bypasses it for internal services and accepts STORAGE_NO_PROXY for additional private endpoints. Resource exhaustion was resolved by pruning unused regular build layers plus the two finished Go caches; all main/test service data was preserved.
- A final full storage run adding real restic encrypted S3 backup, read verification and restore is running in session 7704, log /tmp/luma-storage-final-integration.log. It uses .data/bin/restic (0.18.1 extracted from its container) and boto3 in .data/storage-test-python. Do not build/tag a new API while it creates command containers. Tests clean only their own storage/restore projects; the earlier retained diagnostic fixtures were explicitly removed.
- Branding source work has started but is uncompiled: config::Branding expanded, branding.rs provides audited DB-owned settings / file-owned mode / environment-owned name and accent, bounded public raster/WOFF2 asset storage in PostgreSQL, migration 0019 and public/admin routes. auth/status includes effective branding. OpenAPI now 167 operations / 68 schemas. Frontend branding, tests, ten-step/unattended setup remain to implement. Do not describe branding as complete.

- Storage final checkpoint: /tmp/luma-storage-final-integration.log passed the full 323-second lifecycle, including actual restic 0.18.1 encrypted S3 snapshot, complete repository read verification and restored-dump hash equality, then fresh Luma restore and access/capability checks. Both disposable projects were cleaned. Backup retention dry-run/apply tests pass and preserve unmarked/symlinked data. ClamAV protocol tests pass; a real signature database deployment remains manual.
- Branding frontend source: shared branding store/Brand/BrandFooter, admin settings and public asset upload/removal, login/public header/footer wiring, runtime favicon/font/background are written. Initial strict check has zero errors/two obsolete scoped image-selector warnings (corrected). First API compile failed; inspect /tmp/luma-branding-api-build.log and fix before proceeding. No branding build has been deployed. Ten-step setup/unattended initialization, bulk tools, error pages/CORS and final release remain open.

- Branding/backend regression fix: the first storage lease ID collided with account deletion, and the first branding lock reused an OIDC lock. New operations now use PostgreSQL's separate two-integer advisory namespace `(1280658753, 1)` for storage and `(1280658753, 2)` for branding. Backend 88f53b34 is deployed to luma-test; /tmp/luma-branding-lock-source was exported/copied. All seven branding API checks and all six account checks pass, including real WOFF2/raster bytes, permissions, safe links, concurrent asset deletion/selection, file ownership and environment precedence. A future storage workflow also checks account deletion after restore. The earlier isolated storage test did not cover account deletion.
- Branding final frontend build/browser chain is running (log /tmp/luma-branding-final-web-build.log and /tmp/luma-branding-browser.log). Do not restart the API or mutate instance policy/branding during those tests. Root/public/login branding, server-rendered public metadata, uploaded fonts/favicon, text escaping and mobile layout are being checked.

## Setup and branding checkpoint

- Branding API: seven checks pass, including real WOFF2 assets, concurrent asset references and file/environment ownership. Appearance/browser branding checks pass. The complete pre-setup browser regression passed all 28 workflows.
- Ten-step setup and unattended initialization are implemented. Five fresh-install API checks pass, including actual probes, concurrent initialization, inherited defaults, permanent closure after account removal and private ShareX receipt on unattended restart.
- The complete ten-step browser workflow passed and uploaded through the actual downloaded SXCU. Desktop and mobile setup screenshots inspected. Explicit select labels fixed a test accessibility lookup; captures should disable motion to avoid capturing entry animations mid-frame.
- Bulk conversion/compression/rename/metadata removal, CORS and richer status pages are now implemented in source. Their dedicated verification is running; do not mark final quality complete. Main deployment/archive remain untouched.

## Release verification in progress

- Setup, branding, bulk image operations, custom status pages, exact-origin CORS, shared image transitions and accessibility corrections are implemented. The last dedicated accessibility run passed every core-flow axe scan; npm audit reports zero findings.
- Dependency updates compile and pass thirteen Rust tests: SQLx 0.9.1, object_store 0.14.2, Hickory 0.26.4, MaxMind 0.27.3 and ZIP 9.8.2. Raw Rust scanning is retained, with a time-limited, exact-version public-key-only review for the upstream OIDC RSA dependency. The optional SQLite lockfile is being updated to its patched version.
- Full regression exposed stricter DNS absolute-name comparison after the Hickory update; queries now use absolute names while response identity/question validation stays enforced. CORS headers now survive framework error normalization. Final rebuild and regression pending.
- CI workflow and reproduction runner are supplied; README/security/library/API docs now reflect the expanded implementation. Existing main-library metadata and delivery hashes were privately captured for all twelve images before any upgrade. Main deployment and public source archive are still unchanged at this checkpoint.

## Final release checkpoint — 2026-11-27

- All 166 automated tests pass: 13 Rust unit tests, 119 API/worker/setup/retention checks, one full MinIO/restic storage lifecycle and all 33 Chromium workflows including axe accessibility checks. Strict frontend checking reports zero errors/warnings. The generated API contract is current at 168 operations and 71 schemas.
- Final API image: `c8c034f3de83e9cecc98d47beac98aa513ce35fe9514b67df82c80dd7fa25e9f`. Final web image: `c3c936b707032f68e645e55fdd615e7ca18281cea08e25e9cdc0880ab2297715`. Both are deployed to the main instance and isolated test stack. Cargo uses the supplied patched lockfile and checks formatting; npm uses its lockfile.
- Dependency audit: npm zero findings; Rust reduced from 23 advisory records to one exact-version, public-key-only RSA review, plus two maintenance warnings. The review expires 2026-12-27 and CI retains the raw report. See DEPENDENCIES.md.
- Regression fixed the upgraded DNS library's absolute-name distinction and preserved CORS/Allow headers when normalizing framework errors. Dedicated DNS and CORS tests and the complete regression pass.
- Main upgraded through all 21 migrations after a private cold snapshot. All twelve existing image IDs, dimensions, folders, privacy settings and delivered original hashes match the pre-upgrade baseline. A new version 2 backup restored into an empty isolated deployment and matched again; the disposable restore was removed, leaving main data and private backups intact.
- Desktop library/viewer and mobile screenshots inspected on the upgraded main instance: no page errors or horizontal overflow. The screenshot helper was adjusted to wait for visible mobile images, consistent with intentional lazy loading.
- Documentation, CI and reproducible source packaging are complete. The archive excludes credentials, dependencies, runtime media/backups and test traces; archive integrity and generated-credential exclusions were checked. Native client, external credential/TLS, hardware, ARM64 and independent audit/load checks remain explicitly manual in TESTING.md. No visible feature is a placeholder.
