# Deployment and configuration

A self-hosted image workspace with an original visual identity, built with **SvelteKit + TypeScript, Rust + Axum, PostgreSQL and Redis**. Organize a library, upload from ShareX, edit and transform images, manage private sharing, and operate local or S3 storage from one deployment.

Start with the [README](../README.md) for a quick introduction. The supported feature set has explicit format, resource and deployment boundaries in [FEATURES.md](FEATURES.md). See [TESTING.md](TESTING.md) for actual verification and manual checks. This is not an independent security certification.

## Start a fresh deployment

Requires Docker Engine, Compose **v2.24.4+**, and approximately 2 GB RAM for the running core stack. Builds need additional memory and disk. Containers run as non-root users; PostgreSQL and Redis have no published ports.

```sh
sh scripts/configure.sh
# Edit .env: PUBLIC_URL must be the exact origin used in your browser.
docker compose up -d --build
docker compose exec api cat /data/setup-key
```

Open **http://localhost:3000**, enter the private setup key and complete the ten-step wizard. It checks PostgreSQL, Redis and real storage access before atomically creating the administrator, settings, first folder and optional ShareX profile. Setup permanently closes after initialization. No default administrator password exists. [Unattended setup](SETUP.md) accepts a protected password file.

Use HTTPS and `PUBLIC_URL=https://images.example.com` for public deployment. A mismatch between the browser origin and `PUBLIC_URL` causes authenticated writes to be rejected. Nginx, Caddy and Traefik examples are supplied in `config/` and `compose.traefik.example.yaml`. Expose only the frontend through the proxy.

Fresh installs have an empty library. The optional `scripts/seed-demo.py` uploads sample photographs into **Sample library · Unsplash**, with [attribution](ASSETS.md). Its generated account is saved in the ignored `.data/dev-account.json`; it is never included in a source export. Public README screenshots use separate synthetic fixtures and original geometric artwork.

## What you can use

- **Uploads:** drag/drop, clipboard, camera/folders, disk-streamed multipart, resumable chunks, pause/retry/cancel, ZIP imports and guarded remote URL imports. Save upload defaults and ShareX profiles with independent rotating keys, folder/date/rule routing and genuine direct-image responses.
- **Library:** grid/masonry/list layouts, full search/filtering, nested tags/folders, smart and manual collections, ratings, pins, favorites, duplicates, palettes, optional local OCR and perceptual similarity. Bulk tools convert/compress copies, rename images and erase retained private metadata.
- **Viewer and editor:** zoom/pan, touch gestures, slideshow, comparisons, clipboard pixels, 14 filters, crop/resize/rotation, colour/effects/watermarks, PNG/JPG/WebP/GIF delivery, layers and flattened redaction, retained versions and non-destructive originals.
- **Image editor tab:** open local or library images, draw movable rectangular/oval regions with soft blur, pixelation, motion blur or solid cover, adjust size/intensity and exact bounds, undo/redo and compare originals. Save editable projects in this browser, download/import portable project backups, export PNG/JPEG/WebP, upload private edited copies or create unlisted direct image URLs. Projects include the original image; shared exports contain only the flattened result. Animation becomes one still frame; local decoding depends on browser format support (20 MB / 16 MP / 8,192 pixels per side). Browser projects do not sync between devices and can be removed by clearing site data.
- **Sharing:** direct/viewer/thumbnail/short URLs, QR and embed snippets, password/account restrictions, expiry, atomic view/download limits, revocation, albums, DNS-verified delivery domains, and one-click **Copy as GIF** with real GIF bytes.
- **Accounts and administration:** configurable registration/invitations/approval, email recovery/verification, TOTP, passkeys, OIDC, custom roles, scoped API tokens, session controls, quotas, moderation, worker queues, maintenance and retained audit events.
- **Analytics and integrations:** real usage reports/charts/CSV, privacy-conscious visitor estimates, optional local country lookup, signed durable webhooks, notifications, API explorer and Python/TypeScript/PowerShell/Flameshot clients. Optional Explore/comments, temporary guests and private upload-request links are disabled until enabled by an administrator.
- **Appearance:** nine themes, system switching, density/spacing/motion/transparency preferences, runtime branding, logo/favicon/fonts, legal/social links, custom status pages and a private-data-free offline shell.

Accepted originals are normalized at import; they are not byte-for-byte archival copies of the source upload. Later transforms preserve that normalized original. Editor redaction affects the newly exported pixels; existing originals and authorized links remain accessible until revoked/deleted. **Unlisted means anyone with the URL can view it.**

Static PNG/JPEG/WebP/BMP/TIFF/ICO and GIF/APNG/animated WebP input are supported. BMP/TIFF/ICO normalize to PNG; animated WebP normalizes to GIF. AVIF, HEIC/HEIF and SVG are explicitly rejected under the brief's safe-format fallback. WebP output is lossless. GIF palette, transparency and looping limitations are documented in [PROCESSING.md](PROCESSING.md).

Default ceilings: 20 MiB input, 24 MP decoded input, 16 MP transformed output, 100 frames / 48 MP buffered animation, 40 MiB encoded output, 20-second isolated processing timeout, two processors per API/worker, and a 512 MiB / seven-day variant cache. GIF-to-GIF processing streams individual frames with separate 6,000-frame / 6-billion-total-pixel work ceilings. Input streams to disk; normalized object writes and delivery remain bounded buffered operations. [Upload details](UPLOADS.md).

## ShareX

Open **ShareX integration**, create a profile and download its `.sxcu`. Import it into ShareX and select the custom image uploader. Profiles have independent keys, routing/defaults and statistics; changing a destination takes effect server-side. Token rotation requires importing a new configuration. These keys grant upload access only.

Exports follow the [official ShareX contract](https://getsharex.com/docs/custom-uploader.html): POST multipart, field `file`, bearer authentication, and `{json:url}`, `{json:thumbnail_url}`, `{json:error}` response expressions. The default result is actual image bytes with the correct MIME type. No ordinary GET request deletes media. Generated exports are exercised through real HTTP uploads; native Windows ShareX and Discord save/favorite behavior require manual verification. A GIF download fallback is available.

## Configuration and storage

Copy the six `config/*.example.toml` files to `app.toml`, `storage.toml`, `security.toml`, `uploads.toml`, `branding.toml` and `analytics.toml` as needed. The additional supplied `processing.toml` controls bounded decoder/cache budgets. Make runtime TOML files readable by container UID 10001; keep secrets in protected environment/secret injection. Unknown keys and invalid bounds stop startup. Deployment configuration follows **environment → TOML → defaults** and requires a restart. Instance policy and user preferences live in PostgreSQL. Branding is database-owned by default; `BRANDING_SOURCE=file` locks its admin form, while `APP_NAME`/`ACCENT_COLOR` lock their individual fields. Nothing silently rewrites TOML. [Ownership rules](BRANDING.md).

Local objects use the `media` volume. NAS mounts must be writable by UID 10001. S3/MinIO/R2 use `STORAGE_PROVIDER=s3` plus bucket, region, endpoint and protected credentials from `.env.example`. API and worker must share configuration and the data volume. Optional `s3` and `scanner` Compose profiles supply pinned-source MinIO and ClamAV. ClamAV failures block uploads when scanning is enabled.

[Storage operations](STORAGE.md) cover owner-scoped deduplication, integrity/orphan checks, conservative GC, verified provider migration, actual MinIO integration, encrypted remote backup and recovery. One primary object store is active at a time. Keep credentials out of source, logs, SXCU exports intended for others, and public backup locations.

## Development and checks

```sh
cd web
npm ci
npm run check
npm run build
cd ..
PUBLIC_URL=http://localhost:5173 docker compose -f compose.yaml -f compose.dev.yaml up -d --build api worker
cd web && npm run dev
```

[TESTING.md](TESTING.md) contains the isolated API/browser/storage commands and verification record. `scripts/test-api.sh` runs all non-storage API suites against dedicated test ports. CI builds both production images, runs the API and Chromium workflows, checks the generated API specification, and scans npm/Rust dependencies. The [dependency review](DEPENDENCIES.md) records one narrowly reviewed RSA advisory and maintenance warnings without hiding the raw report.

A private build CA can be supplied without disabling TLS verification:

```sh
docker build --secret id=ca_bundle,src=/path/to/trusted-ca-bundle --target api -t luma-api .
docker build --secret id=ca_bundle,src=/path/to/trusted-ca-bundle --target web -t luma-web .
```

## Operate and upgrade

1. Create a private backup with `sh scripts/backup.sh /absolute/new/backup/path`. It pauses writers, verifies PostgreSQL plus referenced local/S3 objects and the encryption key, then resumes the previous writers.
2. Upgrade with `docker compose up -d --build`. Migrations run before readiness. Keep matching prior source/images and the backup; downward migrations are not supplied.
3. Test recovery with `sh scripts/restore.sh /absolute/trusted/backup/path` into a **fresh empty deployment**. It refuses an initialized database. Restore configuration/external secrets separately.

Backups contain private images and account data. Use the supplied restic and systemd/retention examples for protected off-host copies. Review storage documentation before running offline migration or deletion commands.

Bypass CDN caching for `/api/*`, `/i/*`, `/t/*` and `/view/*`; authorization and revocation must reach the origin before ETag/cache reuse. Trust forwarded IPs only from explicit operator-controlled proxy CIDRs. Analytics stores daily HMAC estimates and hostname-only referrers, not raw IP addresses or referrer paths.

Further reading: [API](API.md), [accounts](ACCOUNTS.md), [library](LIBRARY.md), [sharing](SHARING.md), [domains](DOMAINS.md), [analytics](ANALYTICS.md), [administration](ADMINISTRATION.md), [integrations](INTEGRATIONS.md), [community](COMMUNITY.md), [security](../SECURITY.md).
