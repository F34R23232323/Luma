# Verification record

## MP4 conversion timeout — 2026-12-27

The previous production build (7c70bab) hit the 90-second deadline after 474 media-element seeks on a local synthetic H.264 recording. The same 24-second, 1920×1080, 30 FPS clip with a moving rectangle over a grid and a 240-frame keyframe interval completed in 13.95 seconds of editor time on the updated production build. It produced 720 frames, 24.00 seconds and about 1.1 MB with seven palette seeks. These are individual Chrome measurements on this machine. A separate noisy MP4 still triggered the 20 MiB guard. Its suggested 706×397 retry completed in 1.25 seconds with zero upload requests.

All 21 video and compressor Playwright cases passed in installed Chrome against the production Node build and mock APIs. The HD regression checks at most seven detached-video seeks and decodes the GIF to verify all 63 distinct positions and cumulative timing. New checks cover WebCodecs being unavailable, advancing the browser clock past the deadline during encoding, manual cancellation, zero uploads on both failures and successful retry. Svelte checks reported zero errors and warnings. The production build passed with the large-chunk advisory. The local Node version was 22.16.0, below SvelteKit's declared 22.17 minimum. CI uses Node 24.

No live upload, user recording, deployment or cross-browser speed was tested. The slower fallback and difficult inputs can still hit the deadline.

## Website GIF links and source settings — 2026-12-27

`npm --prefix web run check` passed with zero errors or warnings. The Node production build passed with the existing large-chunk advisory. All 23 video, compressor and file Playwright cases passed in installed Chrome against that build using a local host-check stub and mocked browser APIs. An initial development-server run had three unrelated file test failures during Vite dependency reload and with an incorrect branding stub. The production rerun used the preview server's 404 behavior for non-host requests.

The HD test decoded the actual GIF bytes submitted to the mock upload endpoint. The 1920×1080 MP4 produced 63 distinct positions over 2.10 seconds at 30 FPS. A 31-second source waited for a trim, then exported 510 frames from 17 seconds. Coverage includes sharing permissions, link reuse, blocked clipboard fallback, edited settings, cancellation and private saves. A separate local noisy 1280×720 MP4 exceeded 20 MiB as a GIF. The suggested 706×397 retry yielded a 45-frame, 1.50-second GIF of about 15 MB with zero upload requests.

The library and desktop/mobile editor previews use synthetic media. No live uploads, deployed API, real ShareX recording or other browser was tested for this change.

## GIF/video tools and ShareX recordings — 2026-12-10

Svelte checks passed with zero errors/warnings and the production build passed with the existing large-client-chunk advisory. Six video browser regressions and four focused UI regressions passed in installed Chrome with mocked APIs. They cover actual GIF/APNG bytes and motion, local WebM conversion/cancellation, playhead/preset controls, unlisted save requests and link reuse, private saves, capture handoff, the GIF library filter, recording-preset persistence and desktop/mobile ShareX controls. Final editor/ShareX refinements were checked with three focused reruns. Refreshed previews use synthetic media and fictional accounts, not production content.

The locked Rust unit suite passed all 20 non-ignored tests in a disposable Linux toolchain. The new opt-in FFmpeg test and metadata/preset test also passed after rebuilding the changed source: all three presets produced real multi-frame GIFs, correct dimensions and approximately two seconds of animation, survived normal image ingestion, and rejected disabled conversion, invalid containers, output-byte overflow and frame-budget overflow. The synthetic 160×90, two-second H.264 fixture measured approximately 0.28s / 62,094 bytes for Fast, 0.80s / 185,699 bytes for Balanced and 1.02s / 249,042 bytes for Detail, including GIF normalization in an unoptimized test build. These compare different quality/FPS presets, exclude network/storage, and are not a deployment speedup claim.

All six `tests/profiles.py` HTTP regressions passed against a dedicated PostgreSQL/Redis/API stack with temporary storage. This includes exported profile configuration, MIME routing, real MP4 → ready GIF delivery, private/anonymous access, revoked tokens, disabled conversion, malformed inputs, byte limits and profile expiry overriding conflicting folder defaults while recording output remains GIF. Those HTTP checks used the API directly through a local forwarding port, not the Svelte streaming proxy. Existing image profile routing, duplicate handling, token rotation and unfiled-library behavior passed too.

Rust formatting and the generated API contract check passed (175 operations / 74 schemas). No migration or lockfile change. API runtime FFmpeg/FFprobe installation requires rebuilding the container; native deployments must install these executables. Live ShareX for Windows, the user's deployed conversion path, end-to-end network latency, production deployment, other browsers and physical devices were not verified. No live URL or credentials were accessed.

## Interface motion — 2026-12-10

Svelte checks passed with zero errors/warnings, and the production build passed with the existing large-chunk advisory. Nine focused Chrome regressions passed: motion preferences and dialog focus, section navigation/history, desktop/mobile dropdowns and inspector/analytics layout, both MP4 upload entry points and upload destinations. The motion test was rerun after strengthening its hover assertion and passed; it verifies full-mode card entrances and a changing illustration transform, subtle fades, no CSS animation in disabled/reduced modes, dialog cleanup and keyboard focus restoration.

The focused synthetic documentation capture passed, including desktop/mobile/light-theme layouts and new upload-hover/dialog snapshots (`workspace-motion.png`, `dialog-motion.png`). These are static interaction-state previews, not recordings of animation timing. Browser tests use mocked APIs; deployment, backend integration, physical devices and other browsers were not verified. No dependency, API or database changes were made.

## Workspace visual refresh — 2026-12-10

`npm run check` passed with zero errors/warnings; the production build passed with the existing large-client-chunk advisory. Six focused Chrome UI regressions passed with a clean runner exit: section URLs/history, desktop/mobile custom dropdowns and ShareX configuration, desktop/mobile analytics and inspector layouts, and upload destination selection. These used mocked APIs, not backend integration.

The focused documentation capture passed with a clean exit, including library, list, filters, folder, 390px mobile and light-theme previews. Screenshots use original synthetic artwork and were visually inspected for the main desktop, mobile and light layouts. The fixture now supplies an empty file inventory instead of a spurious API error. Initial local attempts hit restricted loopback/stuck Windows preview processes; restarting the isolated servers and running outside the sandbox resolved this. No deployment, full browser suite, live integrations or physical devices were verified. No dependencies or backend behavior changed.

## GIF and video card previews — 2026-12-10

`npm run check` passed with zero errors/warnings and `npm run build` passed with the existing large-client-chunk advisory. All five video regression cases reported passing in installed Chrome with mocked APIs, including visibly changing GIF preview frames and decoded nonblank video pixels while paused, plus the existing playback/conversion/export flows. The runner stalled during Windows server teardown and was stopped after all case results; this is not a clean runner exit. The refreshed synthetic media-library screenshot was visually inspected. No live deployment or backend integration was tested. GIF previews use the full stored GIF and preserve its looping; video preview codec support remains browser-dependent.

## Shared non-image workspace UI — 2026-12-05

Svelte checks passed with zero errors/warnings and the production build passed with the existing large-client-chunk advisory. Five focused local Chrome cases reported passing against mocked API data: code editing/draft diagnostics, private paste sharing/revocation, public code viewing, audio/PDF previews with inspector toggling and mobile overflow, and video toolbar navigation through actual GIF export/private-upload requests and PNG frame handoff. The video case needed a longer initial library-ready wait on this Windows runner. Each browser run stalled during teardown after reporting case results and was stopped; these are individual passing case results, not clean runner exits.

New desktop/mobile file workspace screenshots were captured with fictional data and visually inspected. No backend, authorization, format admission or storage behavior changed. PDF/ZIP remain attachment-only, audio remains playback-only, and video/code retain their existing editing tools. Backend integration, other browsers and deployment were not newly verified.

## Media library and video conversion — 2026-12-05

All **43 isolated UI cases passed across the full development-server run and two targeted reruns**. The full run passed 41 cases; a cold Vite dependency reload interrupted the first code-diagnostics check, and the new audio fixture initially omitted valid WAV bytes. Both passed after warmup and fixture correction. Earlier production-suite attempts exposed runner-only issues (missing touch configuration, a stale modal-close selector and an existing test that imports source directly); these were corrected or run on the expected development server.

New coverage uses real synthetic H.264 MP4 and VP9 WebM input: library playback/edit navigation, five distinct GIF frames with exactly one second of decoded duration after trimming, valid GIF download/upload bytes, private image-upload options, captured PNG handoff, cancellation/recovery, invalid signatures/out-of-range starts, compressor video input, audio/PDF previews, filename search and mobile overflow. Original image, compressor, code, ShareX, navigation and pixel checks were retained. API responses are mocked; save tests validate the outgoing image-upload requests and bytes, not backend persistence.

Svelte checks passed with zero errors/warnings; the final production build passed with the existing large-client-chunk advisories. All **seven focused production-browser checks passed** under the application CSP, covering both MP4 upload entry points, actual MP4/WebM conversion, audio/documents, compressor video input and code diagnostics. Final desktop/mobile video editor and media-library previews were refreshed and inspected.

No runtime dependency, API endpoint, database schema or backend processing code changed. Existing file authorization, quotas, scanning and attachment-only PDF/ZIP delivery remain in their owning backend paths. Live deployment, non-Chrome/physical-device behavior, all possible codecs and backend integration were not newly verified. See [VIDEO.md](VIDEO.md) for limits.

## Saved-media navigation and inventory refresh — 2026-12-05

Svelte checks passed with zero errors/warnings; the production build passed with the existing chunk-size advisories. Six focused Chrome tests passed against the production frontend and mocked APIs: both MP4 entry points, code diagnostics/drafts, private paste sharing/revocation, public code rendering, and editor interactions. MP4 tests now verify Done and Open Files & Code navigate to the exact saved file, show its download, and expose it in the inventory, including an upload started with Files & Code already active. The upload preview was refreshed and inspected. Initial public-view checks failed because the temporary host fixture returned an invalid successful branding response; after returning 404 for absent branding, all six passed.

This is a frontend discoverability/refresh fix, not evidence of failed storage writes. Videos remain in Files & Code rather than the image-only library. Real backend persistence, playback and deployment were not newly tested.

## Main-dialog MP4 uploads — 2026-12-05

`npm --prefix web run check` passed with zero errors/warnings; the production build passed with the existing large-client-chunk advisories. Four focused Playwright checks passed against the production frontend and mocked API responses in local Chrome: MP4 picker upload, workspace drag-and-drop with an uppercase extension and empty MIME type, existing image destination defaults, and clipboard image uploads. The MP4 checks assert multipart bytes reach `/api/v1/files` without image options or image-session creation, and that completed files offer Files & Code rather than a public image URL. The synthetic upload preview was refreshed and visually inspected.

This fixes frontend routing; API signature checks, quota/scanning, storage and the 20 MiB ceiling are unchanged. Real backend uploads, video codec playback, the complete browser suite and deployment were not newly tested. Local isolated fixture/preview ports were 28083/5178. No production service or data was used.

## VS Code-style code editor — 2026-12-04

All **four focused Files & Code Playwright tests passed** against the production frontend with mocked API responses and local Chrome. Coverage includes persistent line numbers, wrapped-line gutter alignment on a visible mobile editor, a 150-line document, indentation/outdent, undo/redo, search/replace, go-to-line, font sizing, keyboard focus escape, workspace shortcut isolation, diagnostics, draft retention, sharing and read-only code. Desktop, mobile and shared-code screenshots were refreshed and visually inspected. CodeMirror virtualizes offscreen content; the mobile alignment check scrolls the editor into view before measuring it.

`npm run check` passed with zero errors/warnings and `npm run build` passed with large-client-chunk advisories (workspace approximately 636 kB and lazy editor approximately 519 kB before HTTP compression). CodeMirror dependencies were pinned in the lockfile without changing existing package versions; third-party notices are included. Local Node was 22.16.0, below the existing SvelteKit engine minimum; CI uses Node 24.

This frontend-only follow-up used isolated preview/host-check ports 5178/28083. Rust/API tests, the complete browser suite, other browsers, physical mobile devices and deployment were not rerun or verified.

## Files, media and code pastes — 2026-12-04

`npm run check` passed with zero errors/warnings; `npm run build` passed with the existing large-client-chunk advisory. The local Node version was 22.16.0 (CI uses Node 24); npm warned about the existing SvelteKit engine minimum. Only Highlight.js 11.11.1 was added to the committed lockfile; existing versions were preserved. The code tools are a lazy 4.5 MB worker before HTTP compression.

All **19 Rust unit tests passed** under Linux in an isolated Docker toolchain with `--locked`. After the final storage-total/status corrections, the focused file test and locked API build were rerun. `cargo fmt --manifest-path api/Cargo.toml --check` and the generated API contract check passed (175 operations / 74 schemas).

All **three focused Playwright tests passed** against the production frontend with mocked API responses and local Chrome. They cover JS/TS and JSON diagnostics, unsupported-language notices, unknown extensions, escaped HTML, presentation controls, draft retention, editable copies, private saves, share-link controls, public code viewing, revoked-link errors and mobile document overflow. Desktop/mobile/shared-code screenshots were refreshed and visually inspected. The isolated host-check and production preview used ports 28083/5178 because sandbox loopback access was unavailable; the committed normal UI fixture configuration remains unchanged apart from including the new tests.

All **eight real HTTP checks passed** in `tests/files.py`, exercising a dedicated disposable PostgreSQL 17 / Redis 7 / Rust API stack, including migration 0023: private/other-owner access, Origin checks, capability rotation/revocation/deletion, signature and input bounds, attachment/text headers, range and HEAD delivery, account metadata export, scoped personal tokens, quotas, suspended owners and file-inclusive storage totals. These checks use synthetic container signatures to test ingestion/delivery, not real codec decoding.

No production deployment, live S3, antivirus service, real audio/video codec playback, complete backup/restore cycle, automatic expiry after wall-clock passage, physical mobile device or full existing browser/integration suite was newly verified. File-only features do not imply image moderation, transformations, folders or universal syntax checking. See [FILES.md](FILES.md) for the implemented boundaries.

## Compressor download formats — 2026-12-04 (Windows)

All nine compressor Playwright regressions reported passing using local Chrome and mocked API data; the Windows runner then stalled during shutdown without returning a final exit status. New Custom and Discord attachment checks verify actual PNG/JPEG download signatures, matching filenames, identical bytes and extensions inside ZIPs, and format detection despite misleading input MIME/extension. Existing checks cover explicit WebP output, GIF/APNG animation, transparency, fitting and resource limits. `npm run check` passed with zero errors/warnings and `npm run build` passed with the existing large-client-chunk advisory. No backend behavior or visual layout changed; deployment and live Discord acceptance were not tested.

## Workspace routes and transitions — 2026-12-04 (Windows)

`npm run check` passed with zero errors and warnings; `npm run build` passed with the existing large-client-chunk advisory. A focused Playwright UI check against mocked API data and local Chrome passed, covering direct section URLs, back navigation, folder URLs and invalid sections. This does not verify a live deployment or backend integrations.

The 31-test UI suite passed 30 checks; one editor pixel test hit its 45-second timeout during the run and passed when rerun alone. The full synthetic screenshot tour passed on its first run, but captured the Trash gallery while its loading skeleton was visible. The capture now waits for gallery loading; a second run reached setup step 7 before a Windows file write error interrupted it. Relevant workspace previews were refreshed and inspected. Other tour images were retained from the prior capture.

## Browser-local bulk compressor — 2026-11-28 (Windows)

All **30 isolated Chrome UI regressions passed**, including seven compressor workflows. The seven compressor tests also passed against the **production Node build**, exercising the bundled worker under the application's CSP. They verify real PNG/JPEG/WebP/GIF/APNG bytes, GIF palette/LZW decoding on noisy images, distinct animated frames and timing, exact sticker dimensions, APNG input/output, clip/frame-rate handling, explicit still conversion, transparent padding/JPEG matte, target failures and automatic fitting, ZIP entries/CRC checks, batch persistence between panels, per-file failures/retry/cancellation, 50-file/20-MiB admission, dimension rejection, mobile overflow and an axe scan of the compressor. Compression tests recorded no API writes.

`npm run check` passed with **zero errors/warnings** and `npm run build` passed with the existing large-client-chunk advisory. No dependency or lockfile changed. Final compressor desktop/mobile previews were captured from the production frontend using synthetic artwork and mocked API data and visually inspected. The full documentation tour was extended to include the new panel but was not rerun.

This was a local browser/frontend check, not backend integration, deployment or live Discord acceptance. Animated WebP, non-Chrome browsers and physical mobile devices were not independently verified. The browser tool's input/output/pixel/frame/time limits are documented in [COMPRESSOR.md](COMPRESSOR.md), along with linked Discord requirements and the conservative avatar target. Rust/API behavior was unchanged and its tests were not rerun. Local Node was 22.16.0; CI uses Node 24. Because sandboxed loopback connections failed, isolated fixture/dev/production servers ran outside the sandbox on 28082/5176/5177; no production service or data was used.

## Gallery loading and unfiled library — 2026-11-28 (Windows)

All 23 isolated Chrome UI regressions passed, including three new checks for pending/out-of-order gallery responses, failed loads, and unfiled versus folder/Favorites/Trash/collection queries. One existing GIF test was rerun successfully after concurrent screenshot capture interfered with Playwright's shared trace directory; the focused capture was then rerun with a separate output directory. These tests exercise real Svelte UI with mocked API responses.

`npm run check` passed with zero errors/warnings, `npm run build` passed with the existing large-client-chunk advisory, `cargo fmt --manifest-path api/Cargo.toml --check` passed, and `scripts/api-spec.py --check` passed (168 operations / 71 schemas). Python syntax validation passed for the added ShareX API regression. Regeneration also brought existing custom-slug fields into the API schema. The focused synthetic library/list/filter/folder previews were refreshed and visually inspected.

The new API regression uploads through exported ShareX profiles, checks unfiled totals and pagination, confirms folder membership and cross-folder Favorites, then checks moving to the root and Trash. It was **not run** against a backend: native `cargo test --locked` failed because MSVC `link.exe` is missing, and no Luma test images/deployment were present in Docker. No live ShareX client or deployment is newly verified. Chrome fixtures used API port 28081 because this host rejects the usual 18081, with a separately managed Vite server on 5175.

## Independent editor size and intensity — 2026-11-27 (Windows)

All 20 isolated Chrome UI tests passed. Pixel checks establish that 25% intensity blends the same fixed-size effect with the original, while changing size changes the blur radius/block grid. They also cover preview/export agreement, premultiplied alpha on transparent images, ellipse boundaries, fully opaque solid covers, a near-16 MP image at the maximum 800 px size, undo/redo, uploads, and round trips of both historical project modes. New-mode rendering uses a fresh working canvas to prevent reused-canvas filter/clip differences between slider updates and exports.

`npm run check` passed with zero errors/warnings and `npm run build` passed with the existing large-client-chunk advisory. A focused synthetic capture refreshed the desktop and mobile editor previews; both were visually inspected. The usual local fixture port was unavailable on this Windows host, so the fixture ran on 28081 with a separately managed Vite server. API responses were mocked; live deployment, other browsers and backend integrations were not tested for this frontend-only change.

## Image editor intensity — 2026-11-27 (Windows)

This earlier size-multiplier behavior is superseded by the independent controls above; its rendering remains supported for existing projects.

The isolated Chrome UI suite passed all 12 tests after the intensity change, including a new pixel-detail regression for soft blur, pixelation and motion blur. A separate additional test passed on a 4096 × 3906 synthetic image (just under 16 MP), exercising all three effects at maximum size/intensity and verifying that ellipse corners remain untouched.

The checks cover reduced detail at 100% versus 25%, opaque image-edge coverage, exported PNG pixels matching the preview within two channel levels of canvas rounding even when viewing the original, undo/redo, project backup round trips, legacy project compatibility, uploads and the 390px layout. `npm run check` passed with zero errors/warnings; `npm run build` passed with the existing large-client-chunk advisory. Desktop/mobile editor documentation screenshots were refreshed from synthetic fixtures and visually inspected.

These tests use mocked API responses and local Chrome, not live storage, backend integrations, other browsers or deployment. Preview servers were managed separately because Playwright's automatic server lifecycle stalled on Windows.

## Docker formatting fix — 2026-11-27 (Windows)

Reproduced the Docker build's formatting failure locally in `api/src/media.rs` and `api/src/processing.rs`, then applied `cargo fmt --manifest-path api/Cargo.toml --all`. The matching `cargo fmt --manifest-path api/Cargo.toml --all -- --check` passes after formatting. This changes layout only and retains the Docker formatting gate and committed dependency versions.

The full Docker build and Rust unit tests were not rerun for this formatting-only fix: the local Docker Desktop Linux engine is unavailable. Compilation, runtime behavior and deployment are not newly verified by this check.

## Open-source presentation checkpoint — 2026-11-27 (Windows)

The branding/documentation preparation was checked in the Windows source checkout:

- `npm run check`: passed with 0 errors and 0 warnings.
- `npm run build`: passed. Vite retains its advisory about a client chunk larger than 500 kB.
- `npm --prefix web run test:ui`: all 11 existing UI regression tests passed.
- `npm --prefix web run screenshots`: passed; 81 real-interface previews with synthetic fixtures, no page errors, no horizontal document overflow, and visible images loaded before capture.
- Local Markdown targets were checked across all 29 Markdown files with no missing files. Public-source candidates excluded `.env`, runtime TOML, private data, dependencies and build output; a credential-pattern check found no matches. This is not a security audit.

The capture suite covers workspace panels, editing/sharing tools, administration, public routes, mobile layouts, themes, ten setup steps and status pages. Screenshots are not evidence of working backend integrations. PostgreSQL/Redis/API/storage tests, source archive execution and live deployment were not rerun for this presentation change; Python was unavailable in this Windows environment. The implementation verification below is a retained historical record, not a new result from this checkpoint.

## Historical implementation verification

The following verification used real PostgreSQL, Redis, Rust API/worker and production Node frontend containers in a **Linux x86-64** workspace on **2026-11-27**. Every test deployment had separate volumes and loopback ports from the main sample library. Its release results are recorded below.

## Release results

| Check | Result |
| --- | --- |
| Locked Rust release build, formatting and unit tests | Passed; 13 tests |
| Production frontend build and strict Svelte/TypeScript check | Passed; 0 errors / 0 warnings |
| API, worker, setup and retention suites | Passed; 119 tests |
| Full MinIO/restic/storage recovery lifecycle | Passed; 315.5 seconds |
| Complete Chromium/axe regression | Passed; all 33 workflows in 4.0 minutes |
| Generated API contract | 168 operations / 71 schemas; current |
| Main-instance upgrade and fresh restore | Passed; all 12 image IDs, dimensions, folders, privacy and original byte hashes preserved through all 21 migrations |
| Final desktop/viewer/mobile visual check | Passed; no browser errors or mobile horizontal overflow |
| npm dependency audit | 0 findings |
| Raw Rust dependency audit | 1 reviewed RSA advisory, 2 maintenance warnings; see DEPENDENCIES.md |

## Coverage

The Rust build runs 13 unit tests covering transform/input budgets, GIF pixels, folder/path/domain validation, proxy trust and privacy, metadata derivation, scanner framing and storage key recognition. The Docker build uses `cargo fmt --check`, a locked release build and release tests. Frontend builds run strict TypeScript/Svelte checks before compiling.

The Python suite has **120 tests** across 23 files: 119 API/worker/setup/retention checks plus one complete storage lifecycle. These assert authentication and account recovery, TOTP/passkeys/OIDC, scoped token and cross-owner denial, real streaming/resumable/ZIP uploads, decoded pixels/animation, immutable originals and saved versions, generated SXCU routing, private cache reauthorization, atomic share limits/revocation, DNS UDP/TCP and Host isolation, search/OCR/folders/albums, analytics values and privacy, administrative policies, actual signed webhook retries, guest/request admission, branding, setup and CORS.

The storage lifecycle uses a real pinned MinIO build and restic: integrity/corruption detection, conservative GC, source-preserving migration, mismatched-destination rejection, remote reads/writes and private denial, scanner protocol success/detection/failure, all-object backup, encrypted S3 snapshot/read-check/restore, empty-deployment Luma restore, recovered capabilities/versions, overwrite refusal and account deletion after restore.

The **33 Chromium Playwright workflows** use actual uploads, downloads and mutations, not just rendered headings. They cover the library/viewer/editor, pixel-level redaction, touch/clipboard/slideshow, advanced search/collections, analytics, admin/account security, branding/themes, API explorer/webhooks/notifications, public sharing/community/PWA, ten-step setup with its actual SXCU upload, bulk tools with interrupted-chunk retry, all 16 custom status illustrations and a real unreachable-API frontend. Automated axe checks cover sign-in, library, viewer, dark/light settings, admin/mobile and status screens using WCAG 2 A/AA, 2.1 AA and 2.2 AA rules. This does not replace manual assistive-technology testing.

Visual captures are in ignored `test-results/`. The sample library's 12 images are real uploads credited in ASSETS.md. Dashboard/report values come from the database; none are fabricated.

## Reproduce API and browser verification

Use a disposable host/project, never a production instance. Requirements: Docker with Compose v2.24.4+, Node 24, Python 3.11+ with Pillow, and Chromium. Browser tests use `PLAYWRIGHT_CHROMIUM_EXECUTABLE` if supplied, otherwise `/usr/bin/chromium` when installed, otherwise Playwright's managed Chromium.

```sh
sh scripts/configure.sh
python3 -m venv .data/test-python
. .data/test-python/bin/activate
pip install -r tests/requirements.txt
npm ci --prefix web
cd web && npx playwright install --with-deps chromium && cd ..
chmod 755 tests
chmod 644 tests/GeoIP2-Country-Test.mmdb
docker compose -p luma-test -f compose.yaml -f compose.test.yaml build
docker compose -p luma-test -f compose.yaml -f compose.test.yaml up -d postgres redis
export TEST_TRUSTED_PROXIES=$(docker network inspect luma-test_default --format '{{(index .IPAM.Config 0).Subnet}}')
docker compose -p luma-test -f compose.yaml -f compose.test.yaml up -d --no-build --wait
umask 077
mkdir -p .data
docker compose -p luma-test -f compose.yaml -f compose.test.yaml exec -T api cat /data/setup-key > .data/test-setup-key
python3 scripts/api-spec.py --check
sh scripts/test-api.sh
cd web && npx playwright test
```

Run API suites sequentially: they temporarily change policy/branding and restore it. Do not run browser checks during these mutations or restart services during browser tests. Setup tests create/remove only `luma-setup-test` and `luma-setup-browser`. The main test project is retained for diagnosis; delete its volumes only when you explicitly want to discard test data.

The country fixture is synthetic public test data; UID 10001 must be able to read it. Broad test-network proxy trust is only for the isolated forwarding-header fixture and must not be copied to production. The webhook receiver uses a narrow, internal Docker subnet to exercise public-IP SSRF policy without allowing private destinations.

Fresh tests create `.data/test-account.json` with private generated credentials. Playwright traces can contain passwords, cookies and capabilities. Never publish `.data`, traces, generated SXCU exports or backups. CI intentionally publishes only the public Rust advisory report.

## Reproduce storage verification

Build `luma-api` and `luma-web` first. Build the optional MinIO image with `docker compose --profile s3 build minio`. Install `boto3` into your active test Python environment and place a trusted executable of **restic 0.18.1 or compatible** at `.data/bin/restic`. The test also supports its local `.data/storage-test-python` dependency directory.

```sh
python3 tests/storage.py
```

This uses and removes only `luma-storage-test` and `luma-restore-test`; both need ports 18081/13002/19000 free. Allow enough disk for two temporary deployments, full backups and Docker's storage driver. Stop concurrent image builds on small workspaces. During the final dependency regression, one attempt verified restored objects but exhausted disk creating a frontend container. After reclaiming unused build caches, the complete 315.5-second lifecycle passed. The main library was subsequently backed up and restored separately, with all twelve image records and original byte hashes verified.

## Dependency and CI checks

See [DEPENDENCIES.md](DEPENDENCIES.md) and the raw/summary reports. npm audit reports zero findings. Rust retains one explicitly reviewed public-key-only RSA advisory plus two unmaintained-package warnings. The exact-version review expires on 2026-12-27; unreviewed or expired vulnerabilities fail CI.

`.github/workflows/quality.yml` supplies build/API/browser/spec checks and weekly/push/PR dependency scans. Component commands are verified locally; a hosted GitHub Actions run requires this source to be pushed to a repository. Storage lifecycle verification is separate because it needs additional MinIO/restic provisioning and disk.

## Manual deployment checks

### Image editor tab verification (2026-11-27)

The Windows Chrome UI regression suite passed all 11 tests, including five new image-editor tests. These cover drawing/moving regions; all four effects; exact dimensions and zoom; undo/redo; retaining edits when switching tabs; IndexedDB save/reload/resume; portable project export/import and invalid-project rejection; flattened PNG output even while previewing the original; JPEG/WebP file signatures; private versus unlisted upload options and actual request bytes; failed-upload cleanup; and the 390px layout. Desktop and mobile screenshots were inspected. `npm run check` passed with zero errors/warnings and `npm run build` passed (with a large-chunk advisory).

Browser tests mock the API. They verify the existing upload protocol used by the editor, not live storage, deployment, or public URL delivery. Saved projects remain in the current browser; backups include the original image. Animated input is frozen to a still frame. Input formats depend on browser decoding; server-side library import retains its existing format restrictions.

Run the tests with `npm --prefix web run test:ui`. On Windows, `PLAYWRIGHT_CHROMIUM_EXECUTABLE` can point to an installed Chrome executable. This session managed the two preview servers directly because Playwright's Windows server teardown stalled; all assertions and the full test run completed successfully.

### External services and devices

- Native Windows ShareX and PowerShell, Flameshot, Discord GIF save/favorites and live Discord webhooks.
- Production SMTP/OIDC credentials, real domain DNS/TLS/CDN, AWS S3/R2 credentials and host backup timers. Local OIDC, DNS, webhook and real MinIO contracts are covered automatically.
- A real ClamAV signature database and signature freshness; protocol acceptance/detection/fail-closed behavior is covered.
- Positive arbitrary public URL fetching under the deployment's egress policy; this workspace blocks direct public fetches, while SSRF rejection paths are tested.
- ARM64 builds, Safari/Firefox, physical touch/security-key devices, full assistive-technology review, decoder fuzzing, sustained load/HA and independent penetration testing.

These remaining checks require external credentials/services, native clients, hardware or a production-like environment. They are not claimed as completed by the automated suite.

## Delivered source

`python3 scripts/package-source.py /absolute/path/luma-source.zip` exports the complete source, lockfiles, migrations, configuration examples, tests, CI and documentation. It excludes local credentials, runtime dependencies, media, backups and browser traces. The delivered archive was CRC-checked and searched for the generated workspace/test passwords; none were included. Private pre-upgrade and post-upgrade backups remain in the ignored `.data` directory of this workspace.

## Dashboard destination regression — 2026-11-27 (Windows)

`npm run check` passed with zero errors/warnings. The new isolated Chrome regression passed: saved folder/path defaults are ignored by dashboard URL imports, and uploads opened inside a folder retain that destination. API responses are mocked; live deployment is not verified.

## Clipboard images — 2026-11-27 (Windows)

Three focused Chrome fixture tests passed: dashboard destination selection, repeated image paste into the same queue, editable-field preservation, denied clipboard permission guidance, and the editor clipboard button opening pixels without an upload request. `npm run check` passed with zero errors/warnings. Clipboard reads are simulated; real browser permissions and live upload/storage are not verified. Updated editor/upload documentation previews accompany the upload-form refresh.

## Upload form layout — 2026-11-27 (Windows)

Five focused Chrome fixture checks passed for destination selection, clipboard behavior and URL-import layout at 1440px and 390px. After refining mobile spacing, both layout checks passed again. The URL field/button fit, the dialog has no horizontal overflow and footer actions remain within the viewport. `npm run check` passed with zero errors/warnings. Desktop and mobile upload previews were refreshed and visually inspected using synthetic data; remote fetching and live deployment are not verified.

## Upload and ShareX expiry update — 2026-11-27 (Windows)

The complete isolated Chrome UI suite passed all 19 tests. Custom ShareX durations serialize seven days as 168 hours and thirteen hours as 13, retain those values when reopened, and clear to null when disabled. A focused rerun also passed with the custom duration controls and visible footer at 390px. `npm run check` passed with zero errors/warnings, `npm run build` passed with the existing large-client-chunk advisory, and `cargo fmt --manifest-path api/Cargo.toml --check` passed. Lockfiles were unchanged.

Added a Rust test for authenticated-profile-only expiry and duplicate handling, plus an isolated API/worker regression that expires exactly one test-owned ShareX image and checks that it alone enters Trash and that an existing duplicate, a dashboard upload and another profile's image still have no expiry and remain readable after cleanup. These backend tests were **not run**: `cargo test --locked` cannot compile without the MSVC `link.exe` linker; Docker's Linux engine is unavailable. The API-spec check and Python syntax check were also blocked because no Python interpreter is installed. The API request fields/routes are unchanged.

Updated editor, upload and ShareX screenshots use synthetic fixtures and were visually inspected. The broader documentation capture reached the relevant workspace/editor/ShareX screens, then timed out on the unrelated public viewer with the minimal UI preview server; it is not recorded as a full tour pass. No live ShareX client, storage cleanup or deployment is newly verified.

## Long GIF uploads — 2026-12-02 (Windows)

GIF-to-GIF processing now streams frames with separate frame/work budgets. Six processing unit tests passed in an isolated GNU Rust harness, including a 180-frame 640×480 GIF exceeding both former limits, exact decoded pixel/delay preservation with offsets/local palettes/transparency/disposal, comment stripping, thumbnail frame preservation, frame/pixel/encoded-byte rejection, truncated input rejection, legacy-config defaults, and existing static/Discord GIF behavior. The final optimized run passed all six in 1.31 seconds.

The ignored local harness compiled the current synchronous processing code, real transforms, metadata description and Processing config against the repository's dependency versions. It omitted database/async application wiring, used a minimal error wrapper, and replaced random temporary test IDs with process/counter IDs. This is processing verification, not a full API or ShareX integration run. Committed lockfiles are unchanged.

`cargo fmt --manifest-path api/Cargo.toml --check`, `git diff --check` and Python syntax validation of `tests/processing_limits.py` passed. The full locked API tests remain blocked: the MSVC linker is missing; the installed GNU toolchain cannot build required native import libraries. Docker's Linux engine is unavailable, so the extended isolated processing-limit integration test was not run. Native ShareX, live uploads and deployment are not newly verified. Rebuild/restart API and worker to use the change.
