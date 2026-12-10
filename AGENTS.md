# Working on Luma

## Project and source of truth

Luma is a self-hosted image workspace: SvelteKit 3 / Svelte 5 / TypeScript frontend, Rust / Axum API and worker, PostgreSQL 17, Redis 7, and local or S3-compatible object storage. Canonical repository: https://github.com/F34R23232323/Luma.git. The project is MIT licensed. Node.js 24 is used in CI. Use the committed npm and Cargo lockfiles.

Read the current source before changing behavior. `docs/FEATURES.md` describes feature boundaries, `docs/TESTING.md` records validation and limitations, and `DEVELOPMENT.md` is historical implementation context, not proof of current deployment. Never claim that historical checks passed on a new change.

## Directory map

| Path | Responsibility |
| --- | --- |
| `web/src/routes/(workspace)/+layout.svelte` | Shared auth/setup and workspace state; sections have routes at `/workspace/[section]`, while `/` opens the library |
| `web/src/lib/` | Library, viewer, editors, uploads, ShareX, analytics, sharing, admin, themes and reusable UI |
| `web/src/lib/Files.svelte`, `CodeStudio.svelte`, `code-editor.ts`, `api/src/files.rs` | Private files, media playback, code pastes and separate capability links; see `docs/FILES.md` |
| `web/src/lib/MediaLibrary.svelte`, `VideoStudio.svelte`, `video*.ts` | Main-library file cards, browser-local video-to-GIF/APNG/frame conversion and image-editor handoff; see `docs/VIDEO.md` |
| `web/src/lib/Compressor.svelte`, `compression*.ts` | Browser-local bulk compression, Discord presets, bounded worker, GIF/APNG encoders and ZIP downloads; see `docs/COMPRESSOR.md` |
| `web/src/routes/` | Public viewer, albums, Explore, guest/request uploads, account actions, API explorer and status pages |
| `web/src/hooks.server.ts`, `web/src/lib/proxy.server.ts` | Host checks, frontend-to-API streaming proxy and response boundaries |
| `web/static/` | Default logo/favicon, offline shell, manifest and downloadable SDKs |
| `api/src/main.rs` | CLI modes, router, application startup and migrations |
| `api/src/` | Domain modules: authentication, media, processing, storage, sharing, accounts, integrations, analytics and worker |
| `api/src/video.rs` | Bounded FFmpeg/FFprobe H.264 MP4-to-GIF conversion for profile-authenticated ShareX uploads; browser/private file uploads remain separate |
| `api/migrations/` | Ordered SQLx PostgreSQL migrations; add new migrations, preserve existing ones |
| `config/` | Example TOML and reverse-proxy configuration; `processing.toml` holds non-secret processing defaults |
| `compose*.yaml`, `Dockerfile`, `deploy/` | Production, development and disposable test deployments |
| `tests/`, `web/tests/` | Python HTTP/storage tests and Playwright browser workflows |
| `scripts/` | Configure, backup/restore, storage, source packaging, clients, API spec and validation |
| `docs/` | Operator and feature guides, screenshot tour and brand assets |
| `.github/workflows/` | Dependency checks and isolated Docker/API/browser CI |

## Local setup and verification

- Fresh deployment: `sh scripts/configure.sh`, set the exact browser origin in `.env` as `PUBLIC_URL`, then `docker compose up -d --build`. Read the private setup key with `docker compose exec api cat /data/setup-key` and finish the setup wizard. There is no default administrator password.
- Frontend: `npm ci --prefix web`, `npm run check`, `npm run build`. `npm run dev` starts Vite on port 5173. Use the development Compose override and matching `PUBLIC_URL`; see README. On Windows run shell scripts in WSL or Git Bash.
- Rust: `cargo fmt --manifest-path api/Cargo.toml --check`, `cargo test --manifest-path api/Cargo.toml --locked`. Never silently regenerate dependency versions to get a build passing.
- Recording conversion: install FFmpeg/FFprobe for native API runs (included in the API container). Run `cargo test --manifest-path api/Cargo.toml --locked video::tests -- --include-ignored --nocapture` to include the synthetic MP4 conversion test; `LUMA_VIDEO_FIXTURE` can override its fixture path. `tests/profiles.py` covers real profile MP4 uploads in an isolated deployment.
- UI fixtures: `npm --prefix web run test:ui`. Documentation capture: `npm --prefix web run screenshots` (install Chromium first with `cd web` then `npx playwright install chromium`). The capture uses isolated mocked API data and real Svelte UI.
- Full integration: follow `docs/TESTING.md`, `compose.test.yaml`, `scripts/test-api.sh` and `web/playwright.config.ts`. Test API/web ports are 18080/13001; the UI preview uses 18081/5175. Never run destructive fixtures against a user's deployment.
- API contract: update `api/openapi.json` and `docs/API-REFERENCE.md` using `scripts/api-spec.py` when applicable; run its `--check` mode. Keep downloadable `web/static/sdk/` clients aligned with `scripts/` clients.
- Run checks appropriate to the change, report failures honestly, and distinguish synthetic screenshots from real backend tests. Do not mark live SMTP, OIDC, S3, DNS/TLS, ShareX or deployment verified without evidence.

## Architecture and invariants

- Use Svelte 5 runes and typed props; reuse existing components, CSS tokens, Lucide icons and locally hosted Inter. Preserve keyboard focus, touch behavior, contrast, reduced motion and mobile navigation. Avoid new dependencies for simple features.
- Retain the ink/lavender identity and configurable branding. Default mark: `web/static/favicon.svg`; public artwork: `docs/assets/`. Do not override an operator's custom branding.
- Every protected original, thumbnail, transform, version, album and cached response must authorize before serving bytes or honoring ETags. Preserve immutable media IDs and existing URLs. Unlisted URLs are bearer capabilities, not authenticated private access.
- Cookie mutations require the configured Origin; bearer ShareX uploads are separate. Preserve the streaming proxy, Host handling, CSP, scope/role/ownership checks and delivery-domain isolation. Do not add unauthenticated Svelte actions that bypass API checks.
- Uploads use bounded disk streams and isolated processors. Preserve byte/pixel/frame/time/concurrency limits, signature checks, safe ZIP paths, SSRF checks and scanner fail-closed behavior. SVG, AVIF and HEIC inputs are intentionally unsupported.
- Non-image files use a separate inventory and preserve original bytes. Keep their quota/storage references, scanner checks and owner/capability authorization intact; code is never executed, and PDF/ZIP delivery is attachment-only.
- Imported image originals are normalized; later edits preserve that normalized original. Redaction only flattens the newly exported image, so never imply that originals or existing links have disappeared. Browser editor projects contain original pixels and are local to that browser.
- API and worker share storage/configuration. Database migrations must preserve data. No production volume removal, broad cleanup, destructive restore or migration without explicit task authorization.
- Configuration precedence is environment → TOML → defaults; instance policy/preferences live in PostgreSQL. Branding has explicit database/file/env ownership. Never rewrite operator config silently.
- Preserve privacy-conscious analytics, encrypted capability credentials, hashed session/API tokens, owner-scoped deduplication and conservative garbage collection. Consult `SECURITY.md` and the relevant feature guide before changing these paths.

## Commits, pushes and user-visible updates

The maintainer wants completed updates committed and pushed so users can follow development. Treat that as the default workflow for authorized implementation work in this repository, unless the current task explicitly asks for review-only work or no commit/push.

1. Inspect `git status`, current branch and remotes first. Preserve unrelated local edits; never overwrite work or reset history. In a source export without `.git`, verify the intended remote and its existing history before initializing/connecting it.
2. Complete the implementation, docs and appropriate checks. Update `CHANGELOG.md` for user-visible changes; refresh relevant preview images for visual changes. Keep scope and validation clear.
3. Inspect the staged diff and file list for secrets, private data, generated build output and unrelated changes. Stage deliberate paths; never blindly commit everything in a dirty workspace. `.gitignore` is a guardrail, not a substitute for inspection.
4. Use focused conventional commit messages such as `feat(editor): add region snapping`, `fix(uploads): preserve retry state`, or `docs: refresh visual tour`.
5. Fetch before pushing; preserve remote commits and resolve divergence without destructive rewriting. Push to the intended authorized branch. For forks/contributors, push a feature branch and open a PR; respect branch protection. Never force-push, delete branches or bypass CI to complete a task.
6. Confirm the remote contains the commit. Report branch, commit, checks and any blockers. Never say work was published if only the local commit succeeded. If access is unavailable, keep the finished local work and explain the exact failure.
7. Do not create release tags, publish packages, change repository visibility or deploy services unless the task authorizes those actions. A source push is not a deployment.

## Public repository hygiene

Never commit secrets, `.env*` other than `.env.example`, runtime TOML, private media, `.data`, backups, auth/setup keys, generated `.sxcu` files, traces, dependency folders or build output. Use reserved `.example` / `.test` addresses and fake identities in docs. Preserve third-party licenses and `docs/ASSETS.md`. Do not publish raw vulnerability details or user data in issues.

Use the exact approved license. Keep README commands usable from a fresh clone. Prefer clear, accurate documentation to unsupported claims; explain relevant operational and format limitations. Update this guide when architecture, commands or contribution workflow changes.
