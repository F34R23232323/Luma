# Upload pipeline

All image imports pass through the same signature/decoder validation, normalization, owner checks, storage quota and durable thumbnail jobs. Uploaded metadata is stripped. Transformations never overwrite the stored library original. Input bodies stream to temporary files instead of accumulating the multipart body in RAM; image decoding and object writes are bounded buffered operations.

## Resumable uploads

ShareX profile bearer uploads also accept bounded H.264 MP4 recordings and convert them to GIF using `options.video_gif` (`fast`, `balanced`, `detail`, `disabled`; default `fast`). This applies only to `/api/v1/upload` with a profile token, not general resumable/file uploads. See [VIDEO.md](VIDEO.md#sharex-mp4--gif) for limits, privacy, FFmpeg requirements and timing fields. Recording output stays GIF after folder defaults; explicit profile expiry is preserved. Updated SXCU exports register both image and file uploader destinations.

Paste an image with **Ctrl+V / ⌘V** in the workspace to open the upload queue, or paste repeatedly inside the dialog to add more images. **Paste images** also reads image data from the clipboard when the browser grants access (HTTPS or localhost). Text/URL fields keep ordinary text paste. Uploads still require the Upload images button. In **Image editor**, use **Paste image** or the same shortcut to edit locally before uploading; existing unsaved edits retain their replacement confirmation. Clipboard buttons explain the keyboard fallback when access is denied.

`POST /api/v1/uploads` accepts `filename`, `size`, optional `fingerprint` (lowercase SHA-256 of the exact original bytes), and optional `options`. It returns an upload ID, 1 MiB chunk size and 24-hour expiration. Send `PATCH /api/v1/uploads/{id}` with `Content-Type: application/octet-stream`, `Upload-Offset` and up to 1 MiB of bytes. Offset conflicts return 409. Read `GET /api/v1/uploads/{id}` to recover the confirmed offset. File data is synced before committing that offset; a retry truncates uncommitted trailing bytes.

`POST /api/v1/uploads/{id}/complete` verifies size/fingerprint, imports the image and records its response atomically with the image transaction. Repeated completion returns that response. `DELETE /api/v1/uploads/{id}` cancels the reservation. Every route checks owner and role; cookie writes require Origin, while personal tokens require the `upload` scope.

The browser preserves confirmed chunks on pause, network interruption and refresh. After refreshing, open Upload and choose the exact original file from the interrupted-upload panel. A file hash prevents combining unrelated files with the same name and size. Cancel abandoned entries to release reservations immediately; the worker removes expired sessions and orphaned temporary files.

Limits: 20 MB per input, ten pending uploads per account, 1 GiB total reserved input space, four simultaneous import handlers per API process, and two image processors. Account quota includes pending reservations. These are conservative bounds, not a claim of distributed high-volume capacity. Node's request cap is 22 MB; the API enforces the lower file and chunk limits.

## Defaults and imports

GIF uploads that retain GIF output now decode and re-encode one indexed frame at a time, preserving frame timing, palettes, transparency and disposal while stripping comments/application metadata. The default limits are 6,000 frames and 6 billion total canvas pixels (`width × height × frames`), with the existing 20 MiB input, 24 MP canvas, 40 MiB output and 20-second child timeout. These are independent ceilings, not a guaranteed recording duration. GIF thumbnails/transforms also stream frames and charge both input and output pixels against that work budget.

For ShareX recordings, keep the profile/folder output format on original or GIF. Conversion to APNG and other buffered animation paths retain the 100-frame / 48 MP limits. Operators can lower `gif_max_frames` and `gif_pixels` in `config/processing.toml`; existing configs receive these defaults without rewriting their other settings. Rebuild/restart both API and worker after updating the source. No SXCU re-export is needed for this processing change.

The dashboard upload dialog starts at **No folder · library root**. It ignores saved destination folders and relative paths; opening Upload inside a library folder selects that folder explicitly. Processing and privacy defaults still load. Choosing a folder/directory or ZIP deliberately preserves its structure. API clients that omit options continue to use their saved defaults.

`GET/PUT /api/v1/uploads/defaults` manages folder, collection, visibility, automatic tags, filename pattern, output format, JPEG quality, expiration and duplicate policy. `keep` creates another logical entry; `skip` returns the existing image and its existing permissions and metadata; `reject` returns 409. Duplicate detection uses the normalized content hash within one account. JPEG quality does not imply lossy WebP support; WebP output is lossless.

`POST /api/v1/uploads/remote` accepts `url` and optional `options`. Only HTTP(S), ports 80/443 and globally routable IPs are accepted. Every redirect repeats DNS/address validation; DNS results are pinned to the connection. Internal, loopback, link-local, mapped, transition and documentation addresses are rejected. Credentials, fragments, non-HTTP schemes and proxy inheritance are rejected/disabled. Remote content is streamed under the same size bound. Deployment egress must permit direct public requests; the development environment blocked the positive public fetch check, so that check remains outstanding.

`POST /api/v1/uploads/archive` accepts multipart `file` and optional JSON `options`. ZIP preflight rejects traversal, absolute paths, symlinks, unsupported entries and encrypted/invalid archives. Limits are 300 entries, 100 images, 200 MB extracted, 200:1 compression and the normal per-image limit. The entire structure is checked before imports start; per-image decode failures are then returned individually. Logical folders preserve archive/directory structure. They never map user-supplied paths to physical storage locations.

## ShareX rules

### Screenshot auto-delete

Open **ShareX integration → Configure → ShareX auto-delete → After a custom duration**. Choose a whole number of hours (1–8760) or days (1–365), for example **7 days**, then save the profile. Existing SXCU uploaders use the new setting without re-exporting. The API continues to use the existing profile `expires_hours` field (168 for seven days, `null` for off); there are no new routes, fields or migrations.

The duration is assigned only to **new uploads authenticated with that profile token**, measured from ingestion. It does not update existing images, dashboard upload defaults, other profiles, folders or folder retention. Tokens also work with scripts: Luma identifies the authenticated profile, not the executable or whether the pixels are a screenshot. Use a dedicated token/profile for screenshots and do not reuse it for images you intend to keep.

An explicit profile duration takes priority over inherited folder **expiry defaults**. With auto-delete off, ordinary folder defaults still apply. Folder **retention** is a separate existing policy and may remove images earlier. Expiring profile uploads using duplicate mode `skip` create a separate logical entry so the new entry gets its own deadline; the existing image is never given or assigned a new expiration. Duplicate mode `reject` still rejects. Shared storage objects remain protected by the existing reference-aware garbage collector.

At expiry, original/thumbnail/transformed links stop serving the image. On its next maintenance pass, the worker moves expired profile-authenticated ShareX entries to Trash, checking their stored source, profile ID and image-specific deadline. It permanently removes the record after the instance's trash-retention grace period, then unreferenced bytes are collected. Turning off or changing a profile duration only affects future uploads.

Profiles support `options.upload` (processing/filename/duplicate defaults), `options.rules`, `options.metadata` and `options.url_kind` (`direct` or `viewer`). The first matching rule wins. Rules match detected MIME, original filename, or an explicitly supplied metadata key; `*` and `?` are bounded case-insensitive wildcards. Optional routing subpaths support `{year}`, `{month}`, `{month_name}` and `{day}`. Date folders apply after the rule destination.

Generated SXCU `Arguments.metadata` contains the configured JSON fields. ShareX supplies no implicit application/project context. Re-export after changing fields sent by the uploader; destination and processing rules change on the server without reinstalling the uploader. By default `url` remains direct image bytes; viewer preference changes it explicitly, while `direct_url` remains available.

## Private camera metadata and folder defaults

Delivered files have metadata removed, and EXIF orientation is baked into pixels. `retain_metadata: true` retains selected camera fields (including GPS when present) only in the owner's database metadata; public image information excludes them. Default is false.

`use_folder_defaults` defaults to true. Ancestor folder defaults apply from the root down; the closest folder's configured fields win over the incoming upload options, except an explicit ShareX profile expiration (and its separate-entry duplicate handling) takes priority. Turn this option off to use only the upload/profile options. Folder defaults can set visibility, tags, output format, quality, filename pattern, expiration, duplicates, retained metadata and collection. Folder retention is an independent server rule and cannot be bypassed with this switch.
