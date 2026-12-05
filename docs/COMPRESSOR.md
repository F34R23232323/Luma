# Image and GIF compressor

Open **Compressor** in the workspace sidebar. Add files together, drag files onto the page, or paste images. Choose a preset, adjust the settings, and select **Compress all**. Download individual results or one ZIP with unique filenames. The tool accepts PNG/APNG, JPEG, WebP, GIF, MP4/M4V and WebM. It exports PNG, JPEG, WebP, GIF and APNG (animated PNG uses a `.png` filename).

Compression runs locally; video frames are sampled by the browser media decoder and encoded in a dedicated worker. It does not upload files to Luma or Discord, create library items, replace originals, or change existing links. Downloads contain re-encoded pixels without source metadata. The batch stays available while switching workspace panels, but is not persisted across refresh, sign-out or closing the tab. Save results first.

## Discord presets

Requirements were checked against the linked official Discord sources on **28 November 2026**. These are destination presets, not a guarantee that an account has the permissions, Nitro features or available expression slots needed to upload them. Discord can change limits or run experiments.

| Preset | Official guidance | Luma export |
| --- | --- | --- |
| Emoji | [Recommended 128 × 128 and 256 KB](https://discord.com/blog/beginners-guide-to-custom-emojis); the [upload guide](https://support.discord.com/hc/en-us/articles/360036479811-How-to-Add-Custom-Emojis-on-Discord) says **under** 256 KB. | 128 × 128 PNG or animated GIF, target 249 KiB (254,976 bytes). |
| Sticker | [Exactly 320 × 320, up to 512 KB, PNG/APNG](https://support.discord.com/hc/en-us/articles/4402687377815-Tips-for-Sticker-Creators-FAQ). The [developer API](https://docs.discord.com/developers/resources/sticker) also lists GIF, but this preset uses PNG/APNG to match creator guidance. | Exact 320 × 320, target 500 KiB (512,000 bytes), default five-second clip at up to 15 FPS. Five seconds is a conservative Luma default, not asserted here as a universal Discord hard limit. |
| Avatar | The [server-avatar FAQ](https://support.discord.com/hc/en-us/articles/4409388345495-Per-Server-Profiles) states 8 MB and JPG/PNG/GIF. The general [custom-profile guide](https://support.discord.com/hc/en-us/articles/4403147417623-Custom-Profiles) does not provide a clear general-avatar byte limit. | Conservative 7,800 KiB (7,987,200 bytes), 512 × 512 PNG or GIF, centered crop. This is a working size and conservative target, not a claimed universal avatar requirement. Animated avatars require Nitro. |
| Profile banner | [PNG, JPG or animated GIF under 10 MB, at least 680 × 240](https://support.discord.com/hc/en-us/articles/4403147417623-Custom-Profiles). Image/animated banners require Nitro. | 680 × 240 PNG or GIF, centered crop, target 9,700 KiB (9,932,800 bytes). |
| Attachment | [Current attachment FAQ](https://support.discord.com/hc/en-us/articles/25444343291031-File-Attachments-FAQ): 20 MB free, 50 MB Nitro Basic, up to 1 GB Nitro; some accounts may have experimental limits. These are attachment limits, not avatar/emoji/sticker limits. | Target 19,500 KiB (19,968,000 bytes); up to 1,600 × 1,600 without enlargement. Luma's independent input limit remains 20 MiB. |

Settings use **KiB = 1,024 bytes**. Targets are chosen to fit the stated decimal limits as well as binary interpretations. Every completed output is measured. **Within target** means the encoded file fits the target recorded with that result; **Over target** remains downloadable and needs further adjustment. Changing settings does not relabel an old result: recompress it to apply changes.

## Controls and tradeoffs

- **Format:** Custom and attachment exports can choose a format. Automatic keeps JPEG inputs as JPEG and exports other still images as PNG, including WebP inputs; it uses GIF for animation. Input formats are detected from the file contents, not the filename. WebP output is available when explicitly selected. Discord expression/profile presets choose PNG or GIF, with APNG for animated stickers. Individual downloads and ZIP entries use the actual encoded format. Keeping animation with a still-only output produces an actionable error instead of silently flattening it.
- **Dimensions and fit:** Fit inside preserves aspect ratio and avoids enlargement. Pad keeps the whole image on the requested canvas. Crop fills the canvas from the center. Discord emoji/sticker/profile canvases remain fixed; use Custom to change their size.
- **Quality:** JPEG/WebP quality from 10–100. It does not affect PNG/GIF/APNG. PNG/APNG at “256 / full PNG” keep full RGBA color; lower palette choices quantize colors and alpha.
- **Automatic fitting:** Bounded attempts lower lossy quality, palette size and animation frame count, then dimensions for Custom/attachment exports. Required Discord canvas sizes are never reduced. The smallest measured attempt is retained if the target cannot be reached. More compression can lose detail; a small source may produce a larger export.
- **Animation:** Keep animation, maximum FPS, clip start, clip length (up to 30 seconds), loop on/off, and 16/32/64/128/256 palette choices. Defaults export the first 15 seconds, or five seconds for stickers. Selected frames retain the elapsed time of skipped frames. A one-frame clip is reported as a still. Loop off exports one playback rather than preserving the source's loop count.
- **Transparency:** Preserve alpha for full-color PNG/APNG and WebP, or fill with a selected background. JPEG always uses the selected background. GIF and reduced PNG/APNG palettes use a transparent-or-opaque threshold and may lose soft edges. Cropping and flattening are reflected in the preview and output.
- **Batch:** Per-file progress, errors, retry/removal, cancel, original/output comparison, individual downloads and a ZIP of all successful results. ZIPs include over-target results with their status still visible in the queue. One bad input does not stop the rest of the batch.

## Browser and resource boundaries

Animated decoding requires a browser exposing WebCodecs `ImageDecoder` for the input type, currently tested with Chrome. Use current Chrome or Edge over HTTPS or localhost. An unsupported browser gets a useful error and can explicitly turn off **Keep animation** to export the first frame. Static compression needs OffscreenCanvas and native encoding; unsupported encoders fail rather than mislabel output. SVG, AVIF, HEIC, TIFF, BMP and ICO are not accepted by this browser tool, even if another Luma feature supports some of them.

The queue accepts up to **50 files**, **20 MiB per file**, and **200 MiB total input**. Results are separately capped at 200 MiB per batch and 20 MiB per file. Input signatures and dimensions are checked before native decoding: at most 8,192 pixels per side and 16 megapixels. Animation admission allows at most 500 source frames and 120 million decoded source pixels; these limits apply even when selecting a short clip from a larger source. Retained output frames have a 32-million-pixel working budget. Output dimensions are at most 4,096 per side and 16 megapixels. Each file gets a separate worker, processed sequentially, with a 90-second timeout and immediate worker termination on cancel. These browser-local budgets are independent of the API's upload/processing configuration.

Long, noisy or large animations can exceed the budgets or remain over target. Reduce dimensions, palette, FPS or clip length, or start with a smaller source. Animated WebP is delegated to the browser decoder and has not been separately exercised by the current fixtures. Downloads are not evidence of acceptance by Discord; live account uploads remain a manual check.

## Implementation and verification

The feature adds no runtime dependency or API endpoint. Source lives in `web/src/lib/Compressor.svelte`, `compression.ts`, `compression.worker.ts` and `compression-codecs.ts`. Encoders implement [GIF89a](https://www.w3.org/Graphics/GIF/spec-gif89a.txt), [PNG/APNG](https://www.w3.org/TR/png-3/), and store-only ZIP; native browser decoding and deflate are reused. Encoding strips metadata; it is not a byte-preserving archive.

`npm --prefix web run test:ui` includes the compressor regressions. They use real worker/codec execution and synthetic API responses. Set `LUMA_COMPRESSOR_SCREENSHOTS=1` and run the compressor tests to refresh `docs/screenshots/compressor.png` and `mobile-compressor.png`. See [TESTING.md](TESTING.md) for observed results and [SCREENSHOTS.md](SCREENSHOTS.md) for the previews.

MP4/M4V/WebM now use browser-local video frame sampling and a separate encoding worker, reusing these output controls. Video source/clip budgets differ from image animation admission; see [VIDEO.md](VIDEO.md). Original-video comparisons use a native player.
