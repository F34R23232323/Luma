# Image processing and editing

The normalized original is immutable. URL transformations create cached variants; the editor can save a separate upload or a version attached to the original. Authorization, expiration, trash and share revocation are checked before returning bytes or a conditional `304` response.

## URL parameters

Use `/i/{id}.{png|jpg|webp|gif}`. Query `format` can override the extension. Parameters have a stable order in cache keys; explicit neutral defaults and colour case are normalized. Cache keys include the source object, so different saved versions cannot reuse each other’s pixels.

| Parameter | Accepted values |
| --- | --- |
| `w`, `h` | 1–8192 pixels, within the output pixel budget; one missing dimension preserves aspect ratio |
| `scale` | 1–400 percent; mutually exclusive with `w`/`h` |
| `crop` | `x,y,width,height`, in source pixels, entirely inside the source |
| `fit` | `contain` (default), `cover`, `fill` (stretch), `pad` (exact canvas) |
| `rotate`, `flip` | 0/90/180/270; `horizontal`, `vertical`, `both` |
| `padding` | 0–1024 pixels around every edge |
| `background` | Six or eight hexadecimal digits, optional URL-encoded `#`; flattens over this colour |
| `quality` | 1–100, JPEG encoding quality; PNG/WebP output is lossless |
| `brightness`, `contrast` | −100 to 100 |
| `saturation`, `exposure`, `temperature` | −100 to 200 percent; −3 to 3 stops; −100 to 100 |
| `blur`, `sharpen` | 0–20; 0–10 |
| `vignette`, `pixelate`, `round` | 0–100; block size 1–128; corner radius 0–4096 |
| `watermark`, `watermark_color` | Up to 80 printable ASCII characters, bottom-right bitmap lettering; optional hex colour/alpha |
| `dither` | `true` applies Floyd–Steinberg diffusion to GIF’s reduced colour palette |
| `discord` | `true` repeats a static GIF frame twice with no visible movement |
| `version` | UUID of a saved version belonging to this image |
| `share`, `download` | Existing share capability; `true` sets attachment disposition |

Filters: original, dramatic, noir, sepia, warm, cool, vivid, fade, cinematic, vintage, retro, matte, contrast and glow. Operations run in this order: source crop, resize/pad, rotation, flip, preset, colour adjustments, blur/sharpen, pixelation, watermark, rounded corners, outer padding and background flattening. JPEG uses a white background for transparent pixels unless another background is supplied.

The viewer provides actual encoded file sizes and side-by-side JPEG quality comparisons. Values are measured from generated files rather than guessed from pixel dimensions. A change to adjustments requires a fresh measurement.

## Formats and animation

Quick GIF conversion preserves the image dimensions and does not apply editor effects or dithering. Alpha below 128 becomes transparent before palette generation, preventing nearly invisible background pixels from becoming opaque speckles. GIF supports only 256 colors and binary transparency; PNG remains the exact-color, full-alpha option. Processor cache and delivery ETag version 3 invalidate older conversions.

PNG, JPEG, static WebP, GIF, APNG, BMP, TIFF and ICO are decoded with the Rust `image` pipeline. BMP/TIFF/ICO become normalized PNG. Animated WebP becomes GIF on default import; choose PNG to preserve full alpha as APNG. Animated GIF and APNG remain animated. GIF/APNG transformations apply to every frame and preserve frame delays, within the animation budget. GIF timing rounds to centiseconds. Looping metadata is normalized to infinite repetition. Animated output supports GIF and APNG; JPEG/WebP requests are rejected rather than silently discarding frames.

AVIF, HEIC/HEIF and SVG are rejected in this build. These codecs are not enabled, and SVG is never served as executable content. Unsupported input receives a structured error. The specification permits rejecting formats that cannot be safely decoded. WebP encoding is lossless; no lossy-quality claim is made. GIF has a limited palette and binary transparency. Dithering is optional and trades fine grain for less banding. Real Discord favourites/save behaviour still requires testing in Discord; a normal GIF download remains available.

## Processing budgets

`config/processing.toml` is read on API/worker startup. It controls input/output pixels, total decoded animation pixels, frame count, output bytes, processing timeout, processing/upload concurrency, cache bytes and cache retention. Values can be lowered. Hard ceilings are 24 MP input, 16 MP output, 48 MP buffered animation, 100 buffered frames, 40 MiB output and 60 seconds. GIF-to-GIF imports and transforms stream frames instead: `gif_max_frames` (default/ceiling 6,000) and `gif_pixels` (default/ceiling 6 billion canvas pixels across frames) bound work without retaining the full animation. Input and transformed output each obey this total pixel budget; output bytes are bounded during GIF encoding. Other animation paths keep `max_frames` and `animation_pixels`. Concurrency ceilings are four processing children and eight uploads per service process. Docker adds CPU and memory limits. A processing slot waits at most five seconds before returning a retryable capacity error.

The child process receives validated limits through its environment. A timed-out child is killed. Shared cache admission takes a database advisory lock, evicts oldest files before exceeding the configured byte budget and skips caching results larger than that budget. Setting `cache_bytes = 0` disables new cache writes. The worker also removes aged entries. Old cache entries remain subject to live image authorization.

## Editor and versions

The dedicated **Image editor** workspace tab applies soft blur, pixelation, motion blur or solid cover to rectangular or elliptical regions. For new regions, **Blur size** or **Block size** sets the spatial size in pixels (1–800). **Intensity** independently blends that fixed effect with the original pixels: 100% applies the complete effect; lower amounts retain more original detail without changing the radius or block grid. Pixelation averages the pixels in each block; motion blur averages neighbouring pixels horizontally. Preview, download and upload use the same renderer. Solid cover stays fully opaque regardless of intensity.

Existing browser projects and JSON backups keep their previous effect settings, including both historical opacity and size-multiplier modes. Changing a region's size, intensity or effect switches that region to independent size/amount controls; simply moving or resizing the region preserves its previous effect. Project backups include original pixels, and blur/pixelation/motion remain visual effects rather than secure redaction. Use solid cover to conceal sensitive pixels in a new flattened export.

The browser editor supports crop ratios, resize/rotate/flips, brushes, arrows/lines/shapes, text, highlights, blur/pixelation regions, opaque redaction, watermarks and colour adjustments. Layers can be hidden, reordered or deleted. Undo/redo stores up to 50 operation states, with 100 layers and a 16 MP canvas ceiling. Before/after shows the unchanged original.

Blur and pixelation are visual effects. Use opaque permanent redaction for sensitive pixels. PNG/JPG/WebP export flattens visible layers into pixels and removes retained camera metadata. Hiding a redaction layer excludes it from export. The original remains in the library and is still available to viewers who have access to it.

`GET/POST /api/v1/images/{id}/versions` lists or creates owned versions; POST accepts multipart `file` and optional `label` (80 bytes). `DELETE /api/v1/images/{id}/versions/{version}` permanently removes one. An image retains up to 100 versions. Versions consume logical user quota, inherit the parent’s visibility/lifecycle and do not increase the gallery image count. Deleting a version revokes its cached URLs immediately. Removing the parent eventually cascades to its versions through retention/purge.

Library/folder/collection ZIP exports include `versions.json` and `versions/{image-id}/{version-id}.{extension}` alongside original files and `metadata.json`. The 500-file / 512 MB archive ceiling includes versions. Account JSON exports include version records and exclude storage paths. Original and version objects share the same safe deduplication/garbage-collection rules.
