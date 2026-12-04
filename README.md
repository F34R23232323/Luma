<div align="center">

<img src="docs/assets/banner.png" alt="Luma — A little space for your images. Self-hosted image workspace." width="100%" />

**Your images. Your workflow. Your server.**

A self-hosted home for uploading, organizing, editing and sharing images.<br />Built with SvelteKit, Rust, PostgreSQL and Redis.

[![License: MIT](https://img.shields.io/badge/License-MIT-b7a1ff?style=flat-square&labelColor=151020)](LICENSE)
[![Quality checks](https://github.com/F34R23232323/Luma/actions/workflows/quality.yml/badge.svg)](https://github.com/F34R23232323/Luma/actions)
[![Self hosted](https://img.shields.io/badge/self--hosted-Docker-8dd9be?style=flat-square&labelColor=151020)](#quick-start)

[Quick start](#quick-start) · [Visual tour](docs/SCREENSHOTS.md) · [Documentation](#documentation) · [Contributing](CONTRIBUTING.md)

</div>

## A workspace for the things you create

Luma brings your image library, ShareX uploads, editing tools and sharing controls into one place. Keep files on local storage or an S3-compatible service, choose who can access them, and make the interface your own with nine themes and configurable branding.

![Luma image library](docs/screenshots/library.png)

*Real Luma interface with synthetic demo content. Fresh installations start with an empty library. [See every preview and how to regenerate them →](docs/SCREENSHOTS.md)*

## What you can do

| | Features |
| --- | --- |
| **Capture & upload** | Drag and drop, clipboard, folders, camera, resumable uploads, ZIP imports, guarded URL imports, and ShareX profiles with independent keys and routing. |
| **Organize** | Grid, masonry and list views; folders, tags, favorites, ratings, pins, search filters, collections, duplicate detection, palettes and optional local OCR. |
| **Edit & transform** | Zoom, compare, crop, resize, rotate, filters, layers, text, watermarks, blur, pixelation, redaction, versions and PNG/JPEG/WebP/GIF delivery. A dedicated browser editor supports saved projects and portable backups. |
| **Files & Code** | Private documents, audio/video playback, code pastes with highlighting and syntax diagnostics, custom code themes and expiring share links. [Files guide](docs/FILES.md). |
| **Compress in bulk** | Browser-local image and animated GIF/APNG compression, Discord emoji/sticker/profile presets, adjustable size/quality/frame settings, and individual or ZIP downloads. [Compressor guide](docs/COMPRESSOR.md). |
| **Share on your terms** | Direct links, viewer pages, QR codes, embeds, revocable secure links, passwords, account restrictions, expiration, view/download limits and albums. |
| **Connect your tools** | ShareX configuration exports, signed webhooks, API explorer, Python/TypeScript/PowerShell clients and a Flameshot uploader. |
| **Understand your library** | Dashboard widgets, usage charts, CSV exports and privacy-conscious traffic estimates. |
| **Run your instance** | Accounts, invitations, roles, quotas, TOTP, passkeys, OIDC, API tokens, moderation, job monitoring, audit logs and verified delivery domains. |
| **Make it yours** | Nine themes, appearance controls, custom branding, optional community Explore/comments, guest uploads, upload requests and an offline shell. |

[Full feature matrix and boundaries →](docs/FEATURES.md)

## Take a look around

| Your workspace | Your creative tools |
| --- | --- |
| ![Dashboard](docs/screenshots/dashboard.png) **Dashboard** — usage and activity at a glance. | ![Image editor](docs/screenshots/image-editor.png) **Image editor** — local editing, regions and exports. |
| ![ShareX integration](docs/screenshots/sharex-integration.png) **ShareX** — from a screenshot to a link. | ![Viewer](docs/screenshots/viewer.png) **Viewer** — inspect, transform and share. |
| ![Appearance](docs/screenshots/settings.png) **Appearance** — set the mood of your workspace. | ![Administration](docs/screenshots/administration.png) **Administration** — manage your deployment. |

The [complete visual tour](docs/SCREENSHOTS.md) covers the library, editors, uploads, sharing, analytics, settings, administration, public routes, setup, mobile layouts and status pages. Previews use fictional accounts, original geometric artwork and synthetic metrics; they demonstrate the interface, not live backend verification.

## Quick start

You need Git, Docker Engine with Compose **v2.24.4+**, and about **2 GB RAM** for the running core stack. Building needs additional resources. On Windows, run the shell commands in WSL or Git Bash with Docker available.

```sh
git clone https://github.com/F34R23232323/Luma.git
cd Luma
sh scripts/configure.sh
# Edit .env and set PUBLIC_URL to the exact browser origin.
docker compose up -d --build
docker compose exec api cat /data/setup-key
```

Open **http://localhost:3000**, enter your private setup key, and finish the setup wizard. It checks the database, Redis and storage before creating your administrator account. **There is no default administrator password.**

For a public instance, configure HTTPS and set `PUBLIC_URL=https://images.example.com`. Use the supplied Caddy, Nginx or Traefik examples and expose the frontend through your proxy. API, worker, database and Redis should remain private.

[Setup guide](docs/SETUP.md) · [Deployment and configuration](docs/DEPLOYMENT.md) · [Environment example](.env.example) · [Storage and backups](docs/STORAGE.md)

### Connect ShareX

1. Open **ShareX integration** and create an upload profile.
2. Download its `.sxcu` configuration and import it into ShareX.
3. Select the custom image uploader and take a screenshot.

Each profile has its own upload key and routing/defaults. Keep exported configurations private. Rotating a key requires importing a new configuration. [ShareX and integrations →](docs/INTEGRATIONS.md)

## Development

Use **Node.js 24**, npm, Docker Compose, and a current stable Rust toolchain when working on the API directly.

```sh
npm ci --prefix web
npm run check
npm run build

# Start the backend with the development origin.
sh scripts/configure.sh
PUBLIC_URL=http://localhost:5173 docker compose -f compose.yaml -f compose.dev.yaml up -d --build api worker
npm run dev
```

Vite runs on port **5173**. The development Compose override publishes the API on **8080**. Production runs the Node frontend on **3000**, with API port 8080 internal to the Compose network.

```sh
# Rust checks
cargo fmt --manifest-path api/Cargo.toml --check
cargo test --manifest-path api/Cargo.toml --locked

# Isolated UI fixtures and documentation screenshots
cd web
npx playwright install chromium
npm run test:ui
npm run screenshots
```

The screenshot command starts its own local preview services; PostgreSQL and Redis are not needed. For real API/browser integration tests and disposable test deployments, follow [TESTING.md](docs/TESTING.md). CI builds production images, runs isolated integration/browser suites, checks the API specification and reviews dependency advisories.

Read [AGENTS.md](AGENTS.md) for the architecture map, commands, coding rules, data boundaries and commit/push workflow. Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. User-facing updates belong in [CHANGELOG.md](CHANGELOG.md).

## Documentation

| Area | Guides |
| --- | --- |
| Start & operate | [Setup](docs/SETUP.md), [deployment](docs/DEPLOYMENT.md), [storage / backup / restore](docs/STORAGE.md), [administration](docs/ADMINISTRATION.md) |
| Images | [Uploads](docs/UPLOADS.md), [library](docs/LIBRARY.md), [processing and limits](docs/PROCESSING.md) |
| Sharing | [Sharing](docs/SHARING.md), [delivery domains](docs/DOMAINS.md), [community](docs/COMMUNITY.md) |
| Accounts & appearance | [Accounts](docs/ACCOUNTS.md), [branding](docs/BRANDING.md), [brand assets](docs/assets/README.md) |
| Developers | [API](docs/API.md), [API reference](docs/API-REFERENCE.md), [integrations](docs/INTEGRATIONS.md), [agent guide](AGENTS.md) |
| Verification | [Testing](docs/TESTING.md), [dependency review](docs/DEPENDENCIES.md), [security](SECURITY.md), [asset attribution](docs/ASSETS.md) |
| Explore the project | [Screenshots](docs/SCREENSHOTS.md), [feature matrix](docs/FEATURES.md), [analytics](docs/ANALYTICS.md), [changelog](CHANGELOG.md) |

## Know the boundaries

- **Unlisted means anyone with the URL can view it.** Secure-link revocation does not revoke a separate public/unlisted direct URL.
- Uploads are normalized at import; originals are not byte-for-byte archival copies. Later edits preserve that normalized original. Redaction affects the new flattened export, so revoke/delete originals separately when necessary.
- Browser editor projects contain the original image, stay in the current browser and do not sync. Local editing flattens animation to a still frame.
- PNG/JPEG/WebP/BMP/TIFF/ICO and GIF/APNG/animated WebP input are supported with documented normalization. SVG, AVIF and HEIC/HEIF are rejected. Default upload limit is 20 MiB; other processing budgets are in [PROCESSING.md](docs/PROCESSING.md).
- Luma has not received an independent security audit. Operator-specific integrations and production environments need their own verification; see [SECURITY.md](SECURITY.md) and [TESTING.md](docs/TESTING.md).

## License & credits

Luma is available under the **[MIT license](LICENSE)**. Third-party libraries and assets retain their own licenses; see [asset attribution](docs/ASSETS.md). The default logo is an editable original SVG, the banner is AI-generated artwork, and documentation screenshots show the actual application with synthetic fixtures.
