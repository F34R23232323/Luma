# Files & Code

Open **Files & Code** at `/workspace/files`. This workspace stores documents, audio, video and code alongside Luma's existing image tools. Files are private by default and use the same account storage quota.

The main **Upload** dialog and workspace drag-and-drop also accept MP4/M4V, WebM, supported audio and PDF files. They save privately in Files & Code; image conversion, destination, visibility and expiry settings do not apply. Use **Open media** after upload to play them in the main library or manage sharing. These file uploads are single requests, not resumable image sessions. ZIPs in the main dialog still import images; use Files & Code to store a ZIP unchanged.

After a file upload, **Done** opens a completed file directly in the main Media library. Each completed file also has its own **Open media** button. Both inventories refresh after uploads. Videos and files appear alongside unfiled images, with independent filename search/pagination and file authorization. Video cards and details offer **Edit / make GIF**; see [VIDEO.md](VIDEO.md).

## Formats and limits

Files opened from the media library or Files & Code use the same editor-style layout: a top action toolbar, original preview stage and collapsible **Details** inspector. The inspector shows format, size, creation date and access status; Files & Code also places sharing and deletion controls there. Video opens the video/GIF editor, and code offers editing as a new paste. Audio supports playback, while PDF and ZIP remain download-only. Image painting, cropping and filters do not apply to these originals.

[Desktop file workspace](screenshots/file-workspace.png) · [Mobile file workspace](screenshots/file-workspace-mobile.png). These previews use synthetic data.

| Input | Delivery |
| --- | --- |
| UTF-8 text or code with any filename extension | Escaped text, syntax-highlighted preview and original download; 256 KiB maximum |
| MP4/M4V, WebM | Native browser video controls and seeking |
| MP3, M4A, WAV, Ogg/Opus, FLAC | Native browser audio controls and seeking |
| PDF | Download only; no embedded PDF execution in Luma |
| ZIP | Download only; no extraction or archive preview |

Files are limited to **20 MiB**, or the operator's lower upload limit. Code must be nonempty UTF-8 without binary control characters. Known binary extensions must match their container signatures. Signature checks identify containers, not valid codecs or complete document structure. Browser playback depends on its codecs; original downloads remain available. Server-side video transcoding, thumbnails, subtitles and streaming manifests are not generated. Browser-local GIF conversion and frame capture are available in the editor and compressor.

Image uploads continue through the image library and its existing normalization/processing pipeline. SVG, AVIF and HEIC/HEIF remain unsupported. Unlike imported images, these new file originals are preserved byte-for-byte, including embedded metadata. They are not passed through the image decoder or redaction tools.

## Code studio

Create a paste or import a code file. CodeMirror powers a VS Code-style editing surface with an active file tab, breadcrumbs, always-visible line numbers, active-line highlighting, matching brackets, two-space indentation, undo/redo and a cursor-position status bar. Line numbers remain aligned when code wraps, fonts change or the document scrolls. Shared pastes use the same numbered surface in read-only mode. Language override, Luma ink/Midnight/Paper themes, font sizes, wrapping and copy controls remain available on mobile.

Use **Tab / Shift+Tab** to indent/outdent, **Ctrl/Cmd+Z** to undo, **Ctrl/Cmd+Shift+Z** to redo, and **Ctrl/Cmd+F** to find. The search panel supports replace, case-sensitive matching, whole words and regular expressions; read-only views omit replacement controls. Click **Ln …, Col …** to go to a line. Press **Esc, then Tab** to move keyboard focus out of the editor. Supported editor language modes provide automatic indentation, bracket completion and folding; this is a code-paste editor, not a terminal, project workspace or full language server.

The locally bundled Highlight.js language set supplies highlighting; common extensions are mapped automatically. Unknown extensions are accepted and shown as plain text. Extensionless names such as `Dockerfile` also work when recognized. Highlighting does not imply syntactic correctness.

JavaScript/JSX and TypeScript/TSX use the TypeScript parser for syntax diagnostics; JSON uses strict JSON parsing. The Problems panel lists diagnostics and the editor displays error markers. Click a diagnostic to scroll to and focus its source position. Other languages explicitly report that no syntax checker is available. No type checking, import resolution, runtime execution or remote compilation occurs. Invalid syntax can still be saved and shared.

Highlighting and parsing run locally in a worker with a 256 KiB input bound, a ten-second wall-time budget and at most 30 parser diagnostics. Tools load only when a code preview opens. A timeout or load failure preserves the plain-text view. The bundled language/parser worker is about 4.5 MB before HTTP compression.

Draft text and filename survive workspace navigation in the current tab, but not a reload. Save to persist them. **Edit as new paste** opens a saved paste in the editor and creates a separate file when saved; the original and its share links remain unchanged. Presentation choices are local to the displayed editor/viewer, not embedded in a share link.

## Sharing and deletion

A saved file is accessible only to its owner until they create a share link. Choose 1, 7, 30 or 365 days in the UI; the API accepts 1–365 days. Anyone possessing the complete URL can view/download the file. Share URLs keep the secret in the URL fragment; the viewer sends it only to the file API. Only a SHA-256 hash is stored, and the secret is returned once. The UI provides the link and a copy button even when clipboard access is unavailable.

Each file has one active share capability. Replacing it invalidates the previous link. Revocation, expiry, account suspension and deletion are checked on every metadata/content/range request, before bytes are served. Responses use `no-store`; there is no conditional-cache bypass. File links use the primary application host, not custom image delivery domains.

Deleting is permanent after an explicit UI confirmation; there is no file trash or version history. Existing delayed garbage collection removes unreferenced objects. Anyone who downloaded a file keeps their copy.

## Operations and API

Migration `0023_files.sql` adds a separate file inventory without altering image IDs or URLs. Rebuild the API, worker and frontend together; API startup applies the migration. A source push alone does not deploy it. File storage uses the configured local/S3 object store, owner-scoped deduplication policy, upload concurrency, instance byte limits, optional fail-closed malware scanning, upload rate/daily limits, storage quotas and bandwidth quotas. Originals are part of storage checks, migrations and backup exports; metadata exports omit storage keys and capability hashes. Account deletion cascades to file records and queues object cleanup.

Files do not participate in image folders/collections, Explore, ShareX profiles, transformations, image moderation/reporting or image-level analytics. Account/global storage totals and storage-history samples include files. Administrators can suspend an owner to disable their delivery. Existing image-specific dashboard counts and breakdowns remain image-specific.

All endpoints below are under `/api/v1`:

| Method | Endpoint | Access |
| --- | --- | --- |
| GET | `/files?q=term&page=0` | Owner; 50 results and `more` flag; `images:read` token scope |
| POST | `/files` | One multipart `file` field; upload permission/scope; returns `{id}` |
| GET | `/files/{id}` | Owner or `?token=...`; safe metadata |
| GET/HEAD | `/files/{id}/content` | Owner or `?token=...`; `download=true` forces attachment; single byte ranges supported |
| POST | `/files/{id}/share` | Owner/share permission and `shares:write` scope; JSON `{days:7}` |
| DELETE | `/files/{id}/share` | Owner/share permission and `shares:write` scope |
| DELETE | `/files/{id}` | Owner/library permission and `images:delete` scope |

Owner reads use library permission and `images:read` for personal tokens. Cookie mutations require the exact configured Origin. ShareX profile tokens are not accepted here. Text is always delivered as `text/plain` with `nosniff` and sandbox CSP; documents/archives are attachment-only. See the generated [API reference](API-REFERENCE.md).

## Verification

`npm --prefix web run test:ui -- --grep 'code studio|private paste|shared code'` runs isolated browser fixtures and refreshes the three code previews in `docs/screenshots/`. They show fictional data and do not test backend integrations.

`tests/files.py` runs real HTTP tests using only Python's standard library. It requires `TEST_FILES_DISPOSABLE=1`, `TEST_API_URL`, `TEST_ORIGIN`, `TEST_ADMIN_EMAIL` and `TEST_ADMIN_PASSWORD`. Use a disposable deployment: it creates accounts, changes their quota and suspension, uploads files and deletes records. Never point it at a user's installation. See [TESTING.md](TESTING.md) for the actual validation record and limits.
