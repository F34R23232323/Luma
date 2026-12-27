# Media library and video editing

The main **Media library** at `/` now shows uploaded videos, audio, documents and code alongside unfiled images. Files have their own paginated cards and filename search; images keep their existing layouts, filters and pagination. Image folders, Favorites, collections, Trash and bulk/image-specific filters do not apply to files. The underlying file inventory and authorization remain separate, preserving existing URLs and original bytes.

Open a media card to play or download it, or manage its share link. **Edit / make GIF** opens a stored video in the editor. The main uploader's **Done / Open media** actions now open that file in the library. Files & Code remains available for file management and code pastes.

## Video & GIF editor

For a quick link, choose **Create unlisted GIF link** on a video card, in a video preview or in Files & Code. For a local file, open **Video & GIF editor**, drop the MP4 and choose the same action. Luma converts the clip in the browser, saves the GIF as an unlisted image and copies its direct URL. Anyone with that URL can view the GIF. The original video and its access settings stay unchanged. Both upload and sharing permissions are required.

The **Source** preset starts with the video dimensions, 256 palette entries and the MP4 video track's average frame rate, within the limits below. Variable-rate footage is sampled at a constant rate. If the MP4 timing table is unavailable or the input is WebM, the editor shows a 30 FPS default. Check the dimensions, rate and length above the presets. The full clip is selected up to 30 seconds. For longer library videos the quick action opens the editor and waits for you to select the section and click again.

If a GIF reaches 20 MiB, the editor stops and offers a smaller size based on how much of the clip fit. Retrying creates a local preview. Choose the link action to share it. The estimate can be off when later scenes contain more motion. Use **Source** to restore the initial quality settings without losing your trim.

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

Conversion runs locally using the browser's video decoder and bundled GIF/APNG encoders. Only same-origin and browser-created blob media URLs are allowed by CSP. The browser receives the MP4 reader with the GIF worker. There is no separate conversion service or CDN.

On compatible browsers, streaming GIF export samples up to seven small frames for the palette. The worker then reads the MP4 with Mediabunny and uses WebCodecs to decode the requested timestamps in order. Decoded samples are closed as they are drawn. A browser without WebCodecs, a multi-track video with multiple video streams or an unsupported decoder uses the media element instead. If decoding stops mid-clip, the media element continues from the first missing frame. WebM, APNG and frame capture still use the media element.

- Inputs and outputs: 20 MiB per file. Codec support depends on the browser; H.264 MP4 and VP9 WebM are covered by synthetic Chrome tests.
- Source frames: up to 8,192 pixels per side and 16 megapixels. Source metadata is checked after the browser opens the container.
- Clips start within the first 600 seconds and last up to 30 seconds. Output is limited to 4,096 pixels per side and 16 megapixels per frame.
- Editor GIFs stream through a worker at 1–50 FPS, up to 1,500 frames and 6 billion sampled source pixels. GIF delays use whole hundredths of a second with at least two ticks per frame for playback compatibility. The encoder rounds cumulative timestamps to avoid drift and saves only changed regions. Colors come from a sample of the clip. High-motion footage can hit the file size limit quickly. Share the original video if you need exact colors, audio or higher frame rates.
- Buffered exports such as APNG retain the 500-frame, 120-million-source-pixel and 32-million-output-pixel limits. The compressor also uses streaming for inside-fit video GIFs when automatic fitting is off or the clip exceeds those buffered limits. Streamed exports report their size against the target without multiple palette or frame-rate fitting passes.
- Each conversion has a 90-second deadline, with cancellation and worker termination. For a timeout, use a current WebCodecs-capable browser over HTTPS or localhost. Large videos with long keyframe intervals can be especially slow on the fallback path. If needed, shorten the clip or choose a smaller preset. Infinite-duration/live/nonseekable media is rejected.
- No audio is included in GIF, APNG or captured images. Frame sampling follows requested timestamps; browser seeking and GIF centisecond timing can introduce rounding.

The test clips under `web/tests/fixtures/video-test.mp4` and `.webm` are two-second 160×90 FFmpeg `testsrc2` patterns encoded as H.264 and VP9. The synthetic H.264 fixtures `hd-screen.mp4` and `long-screen.mp4` use a moving rectangle at 30 FPS to exercise HD motion and longer trims. They contain no private media. Run `npm --prefix web run test:ui -- video-regressions` to exercise actual decoding, GIF frame content/duration, capture, cancellation and UI navigation with mocked APIs. See [TESTING.md](TESTING.md) for current validation and [SCREENSHOTS.md](SCREENSHOTS.md) for synthetic previews.
