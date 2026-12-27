# Sample asset provenance

## Public repository branding and previews

The MP4 and WebM fixtures in `web/tests/fixtures/video-test.*` are synthetic FFmpeg `testsrc2` patterns (160×90, 10 FPS, two seconds), generated in a disposable container. Video editor/library screenshots use those patterns and fictional API fixtures; no private footage or third-party stock video is included.

`web/tests/fixtures/hd-screen.mp4` (1920×1080, 2.1 seconds) and `long-screen.mp4` (96×64, 31 seconds) are synthetic, silent 30 FPS H.264 recordings generated with FFmpeg color sources and moving rectangles for the GIF export tests.

The original editable Luma icon lives in `web/static/favicon.svg` and `docs/assets/logo.svg`; the outlined wordmark is in `docs/assets/wordmark.svg`. `logo.png` is a raster rendering of the SVG. The decorative README banner is AI-generated with the built-in image-generation tool; its prompt is retained in [the brand guide](assets/README.md).

The images in `docs/screenshots/` show real Luma pages rendered by Playwright with synthetic API fixtures. Fictional names, reserved example domains, metrics and dates come from `web/tests/preview-data.mjs`. The library thumbnails are original vector landscape studies defined in that fixture and rasterized for browser compatibility. No Unsplash photographs, live accounts, private uploads or operational credentials are used in these screenshots. UI previews do not establish backend correctness. See [the visual tour](SCREENSHOTS.md) for reproduction.

The application itself contains no Slink code, branding, screenshots, or assets. Its icon is original SVG. Interface icons are from Lucide (ISC license). Inter is locally bundled through @fontsource-variable/inter (SIL Open Font License).

The optional `scripts/seed-demo.py` downloads real Unsplash photographs into the ignored development data directory and uploads them through the API. They are organized into a collection explicitly named **Sample library · Unsplash**. Production startup never seeds records or statistics. See the [Unsplash license](https://unsplash.com/license) before redistributing sample images beyond its terms.

| Sample | Image source |
| --- | --- |
| Alpine stillness | https://images.unsplash.com/photo-1464822759023-fed622ff2c3b |
| Where the ocean breathes | https://images.unsplash.com/photo-1518837695005-2083093ee35b |
| The quieter path | https://images.unsplash.com/photo-1441974231531-c6227db76b6e |
| A softer kind of morning | https://images.unsplash.com/photo-1470071459604-3b5ec3a7fe05 |
| Somewhere, a little slower | https://images.unsplash.com/photo-1470770841072-f978cf4d019e |
| After the last light | https://images.unsplash.com/photo-1519681393784-d120267933ba |
| Room to grow | https://images.unsplash.com/photo-1497250681960-ef046c08a56e |
| Golden hour, somewhere | https://images.unsplash.com/photo-1500534623283-312aade485b7 |
| Another point of view | https://images.unsplash.com/photo-1501785888041-af3ef285b470 |
| The long way home | https://images.unsplash.com/photo-1469474968028-56623f02e42e |
| Nothing on the agenda | https://images.unsplash.com/photo-1507525428034-b723cf961d3e |
| A field of possibilities | https://images.unsplash.com/photo-1472214103451-9374bd1c798e |

Photo titles in the development library are editorial labels for the samples, not claimed original photographer titles.

## Analytics country boundaries

`web/src/lib/world.json` is derived from Natural Earth 1:110m admin-0 country boundaries (public domain): https://github.com/nvkelso/natural-earth-vector/blob/master/geojson/ne_110m_admin_0_countries.geojson . Coordinates are projected to a 1000×500 equirectangular SVG canvas. Country shapes do not imply any traffic; chart values come from the database. Natural Earth attribution: https://www.naturalearthdata.com/about/terms-of-use/ .

## Country lookup test fixture

`tests/GeoIP2-Country-Test.mmdb` is MaxMind's synthetic test database from https://github.com/maxmind/MaxMind-DB/tree/main/test-data . Its MIT and Apache notices are included as `tests/MAXMIND-LICENSE-MIT` and `tests/MAXMIND-LICENSE-APACHE`. Only compose.test.yaml loads it; production operators supply their own licensed country database. It is not used as real visitor geography in the main deployment.

## Code studio dependencies

Highlight.js 11.11.1 (BSD-3-Clause) provides locally bundled syntax highlighting. TypeScript (Apache-2.0, version pinned in the npm lockfile) provides local syntax parsing. Their license and third-party notices are distributed in `web/static/licenses/`. Code studio and shared-code previews show synthetic snippets and fictional accounts.

CodeMirror 6 and its editor/parser dependencies provide the numbered editing surface. Their original license notices are bundled in `web/static/licenses/codemirror-notices.txt`; versions are pinned in the npm lockfile.

Mediabunny 1.66.8 (MPL-2.0) reads MP4 samples in the GIF worker. [License and source distribution](../web/static/licenses/mediabunny.txt).
