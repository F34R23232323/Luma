# Changelog

User-visible changes are recorded here alongside their Git commits. Release tags are created separately when a release is ready.

## Unreleased

### Fixed

- Reworked the upload dialog with clear expandable settings, a labelled URL import form, mobile-friendly controls and persistent footer actions.
- Dashboard uploads start with no destination folder, ignoring previously saved folder/path defaults. Uploads opened inside a library folder still select that folder.
- Image editor intensity now increases blur, pixelation and motion strength instead of fading the effect over the original. Maximum intensity applies up to eight times the selected size, with averaged pixel blocks, smoother motion and consistent previews/exports. Existing saved regions retain their appearance until an effect control is changed.
- Formatted the image URL and GIF regression code so API/worker Docker builds pass the Rust formatting gate.

### Added

- Custom ShareX profile auto-delete durations in hours or days, scoped to future profile-token uploads. Expiry overrides folder expiry defaults and keeps duplicate captures separate so existing images retain their original lifetime.
- Clipboard buttons in the upload dialog and image editor, keyboard paste into an open upload queue, and browser-permission fallback guidance. Text fields retain normal paste behavior.
- Public-source project documentation, MIT license, contributor guide and pull request template.
- `AGENTS.md` with architecture, commands, data boundaries, maintenance guidance, and a commit/push workflow that keeps completed updates visible on GitHub.
- Refined SVG logo, transparent PNG icon, outlined wordmark and illustrated README banner.
- A visual tour of workspace pages, editors, uploads, sharing, administration, public pages, mobile layouts, themes and setup/status screens.
- A reproducible Playwright screenshot command with synthetic data and no dependency on live accounts, PostgreSQL or Redis.
- A documented `.env.example`, deployment guide and stricter source-export/ignore rules for local secrets and generated files.

### Existing platform in the initial source

- Self-hosted image library with ShareX uploads, processing, editors, sharing, local/S3 storage, accounts, analytics and administration. See [FEATURES.md](docs/FEATURES.md) for implemented behavior and limitations and [TESTING.md](docs/TESTING.md) for historical verification.
