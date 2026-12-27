# A look inside Luma

These are screenshots of the **real Svelte application**, rendered with fictional accounts, original geometric artwork and synthetic API responses. They contain no private media or live credentials. They illustrate the interface; they do not verify backend integrations or deployment. Fresh installations start empty.

Desktop: **1440 × 960**. Mobile: **390 × 844**. Capture date: **27 November 2026**.

The library, list and filter previews were refreshed on **28 November 2026** for the Unfiled images view. [Images inside a folder](screenshots/folder-images.png) shows ShareX captures kept in their assigned folder. These four previews use synthetic data at 1440 × 960. To refresh only these views, set `LUMA_DOCS_GALLERY_ONLY=1` when running the screenshot command.

## Files & Code — 4 December 2026

Focused production-frontend captures use mocked API data, at 1440 × 1000 and 390 × 844. Reproduce them with the focused file UI tests described in [FILES.md](FILES.md).

![Code studio](screenshots/code-studio.png)

[Mobile code studio](screenshots/code-studio-mobile.png) · [Shared code viewer](screenshots/shared-code.png)

## Regenerate the tour

From the repository root:

```sh
npm ci --prefix web
cd web
npx playwright install chromium
npm run screenshots
```

The command starts isolated local services on ports **5175** and **18081**, captures the pages, renders the PNG logo, checks browser errors and horizontal overflow, and rewrites this gallery and its [manifest](screenshots/manifest.json). No database is required. Set `PLAYWRIGHT_CHROMIUM_EXECUTABLE` if using a separately installed compatible Chromium. Fixtures live in `web/tests/preview-data.mjs`; interactions live in `web/tests/documentation.capture.ts`. Do not point this harness at a live instance.

Workspace sections have URLs under `/workspace/`, while `/` opens the unfiled library. Preview filenames are not application URLs. Administration screenshots include sections of the same long page. Optional community features are shown enabled in the fixtures. Status previews intentionally return their corresponding HTTP status codes.

The library, dashboard, favorites, trash, editor and mobile library previews were refreshed on **4 December 2026** with synthetic data. The transition itself is animated in the application and is not represented by these still images.

## Workspace and organization

### Image and GIF compressor

Added **28 November 2026** using synthetic artwork and real browser-local compression. These previews do not verify live Discord uploads. Desktop capture is 1440 × 1000; mobile is 390 × 844. Set `LUMA_COMPRESSOR_SCREENSHOTS=1` when running `npm --prefix web run test:ui -- compressor-regressions` to regenerate them. [Controls and limitations](COMPRESSOR.md).

| Bulk compression | Mobile compressor |
| --- | --- |
| [![Image and GIF compressor](screenshots/compressor.png)](screenshots/compressor.png) | [![Mobile compressor](screenshots/mobile-compressor.png)](screenshots/mobile-compressor.png) |

| Image library | List layout |
| --- | --- |
| [![Image library](screenshots/library.png)](screenshots/library.png) | [![List layout](screenshots/library-list.png)](screenshots/library-list.png) |

| Search and filters | Bulk tools |
| --- | --- |
| [![Search and filters](screenshots/library-filters.png)](screenshots/library-filters.png) | [![Bulk tools](screenshots/bulk-tools.png)](screenshots/bulk-tools.png) |

| Dashboard | Favorites |
| --- | --- |
| [![Dashboard](screenshots/dashboard.png)](screenshots/dashboard.png) | [![Favorites](screenshots/favorites.png)](screenshots/favorites.png) |

| Folders | Collections |
| --- | --- |
| [![Folders](screenshots/folders.png)](screenshots/folders.png) | [![Collections](screenshots/collections.png)](screenshots/collections.png) |

| Trash |  |
| --- | --- |
| [![Trash](screenshots/trash.png)](screenshots/trash.png) |  |

## Editing, uploads and sharing

### Media library and video editing

Synthetic captures from 27 December 2026 show the unlisted GIF link action in the library and editor alongside a locally converted, manually trimmed MP4. Regenerate with `npm --prefix web run test:ui -- video-regressions`. [Video workflow and limits](VIDEO.md).

| Media library | Video & GIF editor |
| --- | --- |
| [![Media library](screenshots/media-library.png)](screenshots/media-library.png) | [![Video editor](screenshots/video-editor.png)](screenshots/video-editor.png) |

[Mobile video editor](screenshots/video-editor-mobile.png)

The main upload dialog accepts videos, audio and PDFs alongside images. This synthetic preview shows an MP4 saved through the private file endpoint (5 December 2026).

[![MP4 upload in the main dialog](screenshots/media-upload.png)](screenshots/media-upload.png)

| Shared links | ShareX integration |
| --- | --- |
| [![Shared links](screenshots/shared-links.png)](screenshots/shared-links.png) | [![ShareX integration](screenshots/sharex-integration.png)](screenshots/sharex-integration.png) |

| Browser image editor | Image viewer and transforms |
| --- | --- |
| [![Browser image editor](screenshots/image-editor.png)](screenshots/image-editor.png) | [![Image viewer and transforms](screenshots/viewer.png)](screenshots/viewer.png) |

| Image metadata, tags and ratings | Direct links and sharing |
| --- | --- |
| [![Image metadata, tags and ratings](screenshots/image-details.png)](screenshots/image-details.png) | [![Direct links and sharing](screenshots/image-sharing.png)](screenshots/image-sharing.png) |

| Passwords, expiry and access limits | Image version history |
| --- | --- |
| [![Passwords, expiry and access limits](screenshots/protected-link.png)](screenshots/protected-link.png) | [![Image version history](screenshots/versions.png)](screenshots/versions.png) |

| Layers and image editing | ShareX upload profile |
| --- | --- |
| [![Layers and image editing](screenshots/layer-editor.png)](screenshots/layer-editor.png) | [![ShareX upload profile](screenshots/sharex-profile.png)](screenshots/sharex-profile.png) |

| ShareX routing rules | Upload queue and defaults |
| --- | --- |
| [![ShareX routing rules](screenshots/sharex-routing.png)](screenshots/sharex-routing.png) | [![Upload queue and defaults](screenshots/uploads.png)](screenshots/uploads.png) |

## Analytics, integrations and administration

| Analytics | Integrations |
| --- | --- |
| [![Analytics](screenshots/analytics.png)](screenshots/analytics.png) | [![Integrations](screenshots/integrations.png)](screenshots/integrations.png) |

| Administration | System |
| --- | --- |
| [![Administration](screenshots/administration.png)](screenshots/administration.png) | [![System](screenshots/admin-system.png)](screenshots/admin-system.png) |

| Moderation | Workers & jobs |
| --- | --- |
| [![Moderation](screenshots/admin-moderation.png)](screenshots/admin-moderation.png) | [![Workers & jobs](screenshots/admin-workers-jobs.png)](screenshots/admin-workers-jobs.png) |

| API tokens | Audit & logs |
| --- | --- |
| [![API tokens](screenshots/admin-api-tokens.png)](screenshots/admin-api-tokens.png) | [![Audit & logs](screenshots/admin-audit-logs.png)](screenshots/admin-audit-logs.png) |

| Application branding | Delivery domains |
| --- | --- |
| [![Application branding](screenshots/branding.png)](screenshots/branding.png) | [![Delivery domains](screenshots/domains.png)](screenshots/domains.png) |

| Registration & account policies | Roles & permissions |
| --- | --- |
| [![Registration & account policies](screenshots/policy.png)](screenshots/policy.png) | [![Roles & permissions](screenshots/roles.png)](screenshots/roles.png) |

## Settings, themes and mobile

| Settings | AMOLED Black theme |
| --- | --- |
| [![Settings](screenshots/settings.png)](screenshots/settings.png) | [![AMOLED Black theme](screenshots/theme-amoled-black.png)](screenshots/theme-amoled-black.png) |

| Arctic theme | Obsidian theme |
| --- | --- |
| [![Arctic theme](screenshots/theme-arctic.png)](screenshots/theme-arctic.png) | [![Obsidian theme](screenshots/theme-obsidian.png)](screenshots/theme-obsidian.png) |

| Aurora theme | Purple Glass theme |
| --- | --- |
| [![Aurora theme](screenshots/theme-aurora.png)](screenshots/theme-aurora.png) | [![Purple Glass theme](screenshots/theme-purple-glass.png)](screenshots/theme-purple-glass.png) |

| Ocean theme | Light theme |
| --- | --- |
| [![Ocean theme](screenshots/theme-ocean.png)](screenshots/theme-ocean.png) | [![Light theme](screenshots/theme-light.png)](screenshots/theme-light.png) |

| System Default theme | Account and sessions |
| --- | --- |
| [![System Default theme](screenshots/theme-system-default.png)](screenshots/theme-system-default.png) | [![Account and sessions](screenshots/account.png)](screenshots/account.png) |

| Passkeys, two-factor authentication and API tokens | Storage usage |
| --- | --- |
| [![Passkeys, two-factor authentication and API tokens](screenshots/account-security.png)](screenshots/account-security.png) | [![Storage usage](screenshots/storage.png)](screenshots/storage.png) |

| Notifications | Mobile library |
| --- | --- |
| [![Notifications](screenshots/notifications.png)](screenshots/notifications.png) | [![Mobile library](screenshots/mobile-library.png)](screenshots/mobile-library.png) |

| Mobile image editor |  |
| --- | --- |
| [![Mobile image editor](screenshots/mobile-editor.png)](screenshots/mobile-editor.png) |  |

## Public pages and authentication

| Upload requests | Community Explore |
| --- | --- |
| [![Upload requests](screenshots/upload-requests.png)](screenshots/upload-requests.png) | [![Community Explore](screenshots/explore.png)](screenshots/explore.png) |

| Guest uploads | Public upload request |
| --- | --- |
| [![Guest uploads](screenshots/guest-upload.png)](screenshots/guest-upload.png) | [![Public upload request](screenshots/upload-request.png)](screenshots/upload-request.png) |

| Public album | Public image viewer |
| --- | --- |
| [![Public album](screenshots/album.png)](screenshots/album.png) | [![Public image viewer](screenshots/public-viewer.png)](screenshots/public-viewer.png) |

| API explorer | Password reset |
| --- | --- |
| [![API explorer](screenshots/api-explorer.png)](screenshots/api-explorer.png) | [![Password reset](screenshots/password-reset.png)](screenshots/password-reset.png) |

| Account registration | Email verification |
| --- | --- |
| [![Account registration](screenshots/register.png)](screenshots/register.png) | [![Email verification](screenshots/email-verification.png)](screenshots/email-verification.png) |

| Sign in |  |
| --- | --- |
| [![Sign in](screenshots/sign-in.png)](screenshots/sign-in.png) |  |

## First-run setup

| First-run setup | Setup step 1 |
| --- | --- |
| [![First-run setup](screenshots/setup.png)](screenshots/setup.png) | [![Setup step 1](screenshots/setup-01.png)](screenshots/setup-01.png) |

| Setup step 2 | Setup step 3 |
| --- | --- |
| [![Setup step 2](screenshots/setup-02.png)](screenshots/setup-02.png) | [![Setup step 3](screenshots/setup-03.png)](screenshots/setup-03.png) |

| Setup step 4 | Setup step 5 |
| --- | --- |
| [![Setup step 4](screenshots/setup-04.png)](screenshots/setup-04.png) | [![Setup step 5](screenshots/setup-05.png)](screenshots/setup-05.png) |

| Setup step 6 | Setup step 7 |
| --- | --- |
| [![Setup step 6](screenshots/setup-06.png)](screenshots/setup-06.png) | [![Setup step 7](screenshots/setup-07.png)](screenshots/setup-07.png) |

| Setup step 8 | Setup step 9 |
| --- | --- |
| [![Setup step 8](screenshots/setup-08.png)](screenshots/setup-08.png) | [![Setup step 9](screenshots/setup-09.png)](screenshots/setup-09.png) |

| Setup step 10 |  |
| --- | --- |
| [![Setup step 10](screenshots/setup-10.png)](screenshots/setup-10.png) |  |

## Status pages

| Status 400 | Status 401 |
| --- | --- |
| [![Status 400](screenshots/status-400.png)](screenshots/status-400.png) | [![Status 401](screenshots/status-401.png)](screenshots/status-401.png) |

| Status 403 | Status 404 |
| --- | --- |
| [![Status 403](screenshots/status-403.png)](screenshots/status-403.png) | [![Status 404](screenshots/status-404.png)](screenshots/status-404.png) |

| Status 410 | Status 413 |
| --- | --- |
| [![Status 410](screenshots/status-410.png)](screenshots/status-410.png) | [![Status 413](screenshots/status-413.png)](screenshots/status-413.png) |

| Status 415 | Status 429 |
| --- | --- |
| [![Status 415](screenshots/status-415.png)](screenshots/status-415.png) | [![Status 429](screenshots/status-429.png)](screenshots/status-429.png) |

| Status 500 | Status 502 |
| --- | --- |
| [![Status 500](screenshots/status-500.png)](screenshots/status-500.png) | [![Status 502](screenshots/status-502.png)](screenshots/status-502.png) |

| Status 503 |  |
| --- | --- |
| [![Status 503](screenshots/status-503.png)](screenshots/status-503.png) |  |

## Features beyond a screenshot

Storage migration, encrypted backups, restore, garbage collection, scanner behavior, resumable transport, authorization, webhook signing and external-client delivery are operational behavior. See [storage](STORAGE.md), [uploads](UPLOADS.md), [processing](PROCESSING.md), [integrations](INTEGRATIONS.md) and [testing](TESTING.md) for their workflows and validation boundaries. A screenshot cannot establish these properties.
