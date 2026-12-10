# Media library and video editing

The main **Media library** at `/` now shows uploaded videos, audio, documents and code alongside unfiled images. Files have their own paginated cards and filename search; images keep their existing layouts, filters and pagination. Image folders, Favorites, collections, Trash and bulk/image-specific filters do not apply to files. The underlying file inventory and authorization remain separate, preserving existing URLs and original bytes.

Open a media card to play or download it, or manage its share link. **Edit / make GIF** opens a stored video in the editor. The main uploader's **Done / Open media** actions now open that file in the library. Files & Code remains available for file management and code pastes.

## Video & GIF editor

Library video cards load metadata and seek briefly into the clip to show a paused frame without autoplay or audio. Preview decoding depends on browser codec support. GIF image cards load the full GIF with its stored timing and looping; large GIF previews can use more bandwidth than thumbnails. Deleted images retain their protected Trash preview route.

Open the editor and select **Video & GIF editor**, choose a local MP4/M4V/WebM, or use a library video's editing action. Choose clip start, duration, maximum dimension, frame rate, palette and looping. **Convert to GIF** exports the selected segment without audio; **Capture PNG frame** captures the frame at the start time. Download either result or save it privately to the image library using the normal authenticated image upload pipeline. **Edit captured frame** opens the PNG in the image editor, with its existing unsaved-project confirmation.

The editor has **GIF**, **APNG** and **Frame capture** tabs, Fast/Balanced/Detail presets, a **Use playhead** shortcut and **Preview clip**. It displays planned frames and measured conversion time. Fast uses 320px / 8 FPS / 64 colors; Balanced uses 480px / 10 FPS / 128 colors; Detail uses 640px / 15 FPS / 256 colors. Existing resource limits still apply.

**Save to image library** saves privately. **Save unlisted & copy link** explicitly creates an image anyone with its URL can view, then copies the ready URL; subsequent Copy link actions reuse that saved result. The link appears without waiting for inventory refresh. Clipboard denial leaves a selectable URL. APNG saves use PNG storage with animation preserved within the image pipeline's limits.

The source video remains unchanged in the browser editor. Exporting a clip or editing a captured frame does not alter or remove the source or its existing share links. GIF palette conversion is lossy. No timeline layers, audio editing or video-format export is provided. The separate ShareX import conversion below stores only its GIF result.

## ShareX MP4 → GIF

The profile-authenticated multipart endpoint `/api/v1/upload` accepts self-contained **H.264 MP4** recordings and returns a ready GIF URL. The API image includes FFmpeg/FFprobe; native operators must install both on PATH. This is a new source capability, not evidence about a previously deployed conversion service. Normal browser `/files` uploads still preserve private MP4 bytes.

Choose a recording preset in **ShareX → Upload profiles → Configure → Processing & links**. Existing profiles default to Fast when `options.video_gif` is absent. `disabled` rejects recording conversion. Updated SXCU exports support ImageUploader and FileUploader; select the Luma custom file uploader for MP4 captures. Exporting an existing configuration rotates its token, so update every client using that profile. If a client already sends MP4s to the same endpoint with a valid token, the server preset applies without re-exporting.

| Server preset | Maximum edge | FPS | Palette |
| --- | --- | --- | --- |
| Fast | 480px | 10 | Fixed palette; least conversion work |
| Balanced | 640px | 15 | Per-frame 128-color palette |
| Detail | 800px | 20 | Per-frame 128-color palette; more detail and frames |

No upscaling. Audio and metadata are removed, and GIFs loop indefinitely. The uploaded MP4 is temporary and is not retained as a private file. Profile routing/visibility/tags and expiry still apply; recording output is GIF even if the profile/folder requests a still-image format. The original filename is retained as owner metadata. Use the private file uploader instead if the original MP4 must be preserved.

Limits: up to 30 seconds, 4096px per source side, 16 MP (or lower configured input limit), and the lower profile/instance upload byte limit (at most 20 MiB). The converted GIF is bounded by that same byte limit and the processing output limit. GIF work/frame limits, two decoder threads, processing concurrency and the configured process timeout apply. The original is scanned before parsing; the GIF goes through standard ingestion, quota, normalization and delivery authorization. Subprocesses accept only local file/pipe protocols and MOV input with external data references disabled; output and probe buffers are capped and timeout/overflow kills the process.

**Recordings & speed** explains the tradeoffs and displays the most recent test's `timings.conversion_ms`, `timings.ingest_ms` and `timings.total_ms`. Conversion includes source scanning and preset preparation; ingest includes GIF validation/storage and final URL selection. Total server time starts at handler entry and includes body transfer received by the handler, but excludes client recording, pre-request work and response transit. It is not a promise of end-to-end latency. Test using the exported configuration dialog; the result is a real upload.

## Compressor

The existing compressor also accepts MP4/M4V/WebM. It uses its dimensions, fit/crop/pad, background, palette, FPS, clip and loop controls. Choose GIF/APNG for animation, or disable **Keep animation** for a still image. Automatic fitting can reduce palette/frame count; size targets remain best effort. Download the result individually or in the existing batch ZIP. Original-video comparisons use a video player.

## Bounds

Conversion runs locally using the browser's video decoder and the bundled GIF/APNG encoders in a worker. Only same-origin and browser-created blob media URLs are allowed by CSP. There are no new external services or runtime dependencies.

- Inputs and outputs: 20 MiB per file. Codec support depends on the browser; H.264 MP4 and VP9 WebM are covered by synthetic Chrome tests.
- Source frames: up to 8,192 pixels per side and 16 megapixels. Source metadata is checked after the browser opens the container.
- Clips: start within the first 600 seconds, duration up to 30 seconds, at most 500 sampled frames and 120 million sampled source pixels. The dedicated editor offers 1–30 FPS; the compressor supports its existing maximum of 50 FPS.
- Output: at most 4,096 pixels per side / 16 megapixels per frame and 32 million retained pixels per clip. The editor offers a 2,048-pixel maximum dimension; larger clips may need lower dimensions/FPS/duration to fit the working budget.
- Each conversion has a 90-second deadline, with cancellation and worker termination. Large videos with long keyframe intervals can be slow to seek. Infinite-duration/live/nonseekable media is rejected.
- No audio is included in GIF, APNG or captured images. Frame sampling follows requested timestamps; browser seeking and GIF centisecond timing can introduce rounding.

The test clips under `web/tests/fixtures/video-test.mp4` and `.webm` are two-second 160×90 FFmpeg `testsrc2` patterns encoded as H.264 and VP9. They contain no private media. Run `npm --prefix web run test:ui -- video-regressions` to exercise actual decoding, GIF frame content/duration, capture, cancellation and UI navigation with mocked APIs. See [TESTING.md](TESTING.md) for current validation and [SCREENSHOTS.md](SCREENSHOTS.md) for synthetic previews.
