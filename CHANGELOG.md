# Changelog

User-visible changes are recorded here alongside their Git commits. Release tags are created separately when a release is ready.

## Unreleased

### Changed

- Choose **Create unlisted GIF link** from a video card, Files & Code or the video editor to convert and copy a direct link. GIFs default to the full clip up to 30 seconds, source dimensions up to 4,096px and detected MP4 frame rate up to 50 FPS. Streaming changed regions replaces the editor's buffered GIF limits. Oversized GIFs offer a smaller retry without silently reducing resolution. The source video stays unchanged.

- Added coordinated interface motion: staggered card entrances, soft dialog reveals, dropdown and filter transitions, responsive upload illustrations, navigation/icon hovers, selection/favorite feedback, upload progress and completion animations. Subtle mode uses short fades; animation-off and system reduced-motion settings also disable viewer transitions and dialog movement.

- Refreshed the workspace with stronger typography, an illustrated upload area, clearer active navigation, framed media and folder cards, and coordinated dashboard panels. Styling follows the selected theme and accent, including light mode and compact mobile layouts.

### Fixed

- Long MP4-to-GIF conversions in the video editor now decode frames in order on compatible browsers. This avoids repeated video seeks that could consume the entire 90-second limit. Cancellation and timeout messages now distinguish the two outcomes.
- Library video cards now load a paused video frame before opening. GIF cards play the full GIF directly in both grid and list layouts instead of depending on generated thumbnails.
- Compressor Automatic downloads now keep JPEG inputs as JPEG and export other still images as PNG instead of silently converting them to WebP. Explicit WebP output and animated exports remain available; individual downloads and ZIPs use the encoded format.
- Long GIF uploads (including ShareX recordings) now normalize one frame at a time, preserving animation without the old 100-frame / 48 MP buffered limit. GIF thumbnails also stream frames. Separate GIF work limits and actionable errors retain bounded processing.
- Gallery navigation no longer flashes images from the previous tab or folder while loading; late responses cannot replace the active view.
- The main library now shows unfiled images only, keeping ShareX captures inside their assigned folders. Favorites, collections and Trash still span folders.
- Separated editor effect size from intensity: size controls the blur radius or block grid; intensity blends the fixed effect with the original. Sizes extend to 800 px, with averaged pixel blocks and consistent previews/exports. Existing projects preserve earlier rendering until their effect controls are edited.
- Reworked the upload dialog with clear expandable settings, a labelled URL import form, mobile-friendly controls and persistent footer actions.
- Dashboard uploads start with no destination folder, ignoring previously saved folder/path defaults. Uploads opened inside a library folder still select that folder.
- Formatted the image URL and GIF regression code so API/worker Docker builds pass the Rust formatting gate.

### Added

- ShareX H.264 MP4-to-GIF uploads with Fast/Balanced/Detail presets, bounded FFmpeg processing, ready direct links and conversion/ingest/total timing fields. The new Recordings & speed tab explains settings and shows test-upload timings; SXCU exports also support FileUploader. API containers now include FFmpeg/FFprobe and require a rebuild to use this capability.
- A GIF-only library tab, GIF/APNG/frame-capture editor tabs, speed presets, use-playhead and clip-preview controls, planned frame counts, measured conversion time and explicit unlisted save-and-copy-link with link reuse.

- Non-image files now use an image-editor-style workspace with a toolbar, preview stage, collapsible file inspector and responsive layout in both the media library and Files & Code. Existing video/code editing, playback, downloads and sharing remain format-specific.
- Media library cards bring videos, audio, documents and code alongside images, with playback/download, sharing management and direct video editing. Completed uploads open in the library.
- Video & GIF editor with clip trimming, FPS/dimensions/palette/loop controls, real GIF export, PNG frame capture, private library saves and captured-frame image editing. The compressor also accepts MP4/M4V/WebM for GIF/APNG/still exports. See `docs/VIDEO.md` for browser and resource limits.

- Upload completion now opens saved media directly in Files & Code instead of leaving users in the image-only library; the file inventory refreshes after main-dialog uploads even when already open.

- Fixed MP4 and other supported media/PDF uploads from the main Upload dialog and workspace drag-and-drop: files now save privately in Files & Code instead of entering the image processor.

- Upgraded Code Studio to a VS Code-style editing surface: persistent line numbers in editable and shared views (including wrapped code), inline highlighting, active lines/brackets, indentation, undo/redo, find/replace, go-to-line, folding for supported modes and a cursor status bar.

- Files & Code workspace with private PDF/ZIP, audio/video uploads, seeking, and UTF-8 code pastes; highlighted previews, customizable themes, JS/TS/JSON syntax diagnostics, editable copies, original downloads, and expiring/revocable share links. File storage participates in existing quotas, scanning and backups. See `docs/FILES.md`.

- Workspace sections now have direct URLs under `/workspace/`, with browser back/forward support, folder and collection links, a short section entrance animation, and a loading line during navigation. The editor and compressor stay mounted when switching sections; reduced-motion preferences are respected.
- Browser-local image/GIF compressor with bulk batches, individual/ZIP downloads, measured size targets, Discord emoji/sticker/avatar/banner/attachment presets with linked requirements, adjustable dimensions/quality/palettes/FPS/clips/backgrounds, real animated GIF/APNG exports, progress, cancellation and retry. Files remain on the device; see `docs/COMPRESSOR.md` for browser and size limits.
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
