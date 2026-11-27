# Library and organization

All routes require an authenticated account with the relevant library permission. Bearer tokens also need the corresponding `images:*`, `folders:*` or `collections:*` scope. Object ownership is checked independently of role and token scope.

## Search and indexing

`GET /api/v1/images` accepts `q`, `folder`, `collection`, `favorite`, `trash`, `pinned`, `duplicates`, `tag`, `rating`, `format`, `visibility`, `source`, `after`, `before`, `recent_days`, `min_size`, `max_size`, `min_width`, `max_width`, `min_height`, `max_height`, `color`, `similar`, `distance`, `sort`, `page` and `limit`.

Dates use UTC and `YYYY-MM-DD`; the final date is inclusive. Sizes are bytes. Rating is a minimum from 0 to 5. Nested tags match their descendants. Colour search uses a Euclidean RGB distance of 64 from a sampled dominant palette. Similarity uses a 64-bit average hash and a Hamming distance of 0–32 (default 8). These are approximate visual matches, not semantic search. Exact duplicate search uses normalized SHA-256 content hashes within the current account.

Sort values are `newest`, `oldest`, `name`, `title`, `size`, `views`, `downloads`, `dimensions`, `width`, `height`, `format`, `rating` and `modified`. Pinned images appear first. Pagination defaults to 60, with a maximum of 100 per request.

Search includes the current/original filename, title, description, tags and locally indexed OCR text. OCR is disabled by default. Administrators can enable the local Tesseract English worker; existing static images are queued. Perceptual hashing can also be disabled. Disabling an index stops new work and retains existing indexed values.

`GET/POST /api/v1/searches` lists or saves `{name, query, layout}`. `DELETE /api/v1/searches/{id}` removes an owned saved view. Supported layouts are masonry, grid, list, compact and large. Thumbnail size and recent searches are account preferences. Browser `content-visibility` skips off-screen rendering work while retaining accessible DOM nodes and selection behavior.

`GET /api/v1/tags` includes implicit parents and distinct image counts. `POST` accepts `{name, color, previous?}`; renaming a parent moves its descendants and image assignments. `DELETE` accepts `{name}` and removes that tag subtree without deleting images. Renames cannot exceed the 40-character descendant limit or move a parent into itself.

## Metadata privacy

Ingestion bakes EXIF orientation into the normalized original. Delivered files omit embedded metadata. The optional `retain_metadata` upload flag stores selected camera metadata privately in PostgreSQL, including location if present. Owner responses can include it; public and shared-folder information responses exclude it.

Palette, alpha-channel information, original filename and embedded colour-profile presence are extracted during ingestion. Existing images are backfilled. `PATCH /api/v1/images/{id}` supports `rating` (0–5) and `pinned` in addition to the existing title, description, tag, visibility and organization fields.

## Custom image URLs

Open an image, choose **Share → Custom image URL**, and save a slug such as `blue-art` to use `/i/blue-art.png`. The extension follows the selected output format. The original `/i/{id}.png` link continues to work.

The owner API accepts `PATCH /api/v1/images/{id}` with `{"custom_slug":"blue-art"}`. Slugs are trimmed, lowercased, and must contain 1–80 ASCII letters, digits, hyphens or underscores, starting with a letter or digit. Image IDs are reserved. Names are unique across the instance; conflicts return `409`. Send an empty string to remove a slug; omit the field to preserve it. Changing or clearing a slug retires its previous URL.

Aliases use the same visibility, expiration, trash, moderation, version and transformation checks as image IDs. They do not grant access to private images. Apply migration `0022_image_slugs.sql` with the updated API before using this feature.

## Folders

Create and update folders with a name and optional `parent_id`, `color`, `description`, `icon`, `cover_image`, `pinned`, `favorite`, `defaults` and `retention_days`. Updates require the name; an omitted parent means root, so send the current parent when editing metadata. `clear_cover` and `clear_retention` explicitly clear those fields. Covers must belong to the owner.

Allowed icons: folder, camera, image, code, star, heart, collections and brush. Folder moves serialize per owner, reject cycles and check the entire subtree against the configured maximum depth.

Folder upload defaults inherit from ancestors. The closest configured field wins. Supported fields: visibility, tags, format, quality, filename pattern, expiration hours, duplicate handling, retained metadata and automatic collection. Upload/profile `use_folder_defaults: false` bypasses defaults, but does not bypass retention. Defaults are evaluated against the final routed folder, including relative/date subfolders.

Retention runs periodically in the worker. Existing and future images older than the applicable number of days, measured from their upload date, move to trash. Descendants inherit retention; the shortest applicable period wins. Clearing a child's setting restores inheritance. Server trash retention controls eventual permanent deletion.

`GET/POST /api/v1/folders/{id}/permissions` lists or changes membership. POST accepts `{email, remove?}` and requires the share permission. Members are active, verified accounts on the same server. They can view and download current and future media in the folder and descendants; they cannot edit the owner's images. `GET /api/v1/folders/shared` lists accessible folders; `GET /api/v1/folders/{id}/shared-images?page=0` returns up to 100 safe image summaries. Revocation is checked before every original, thumbnail and cached-transform delivery. Public/unlisted images remain accessible according to their independent visibility.

## Collections

Collections can be manual or smart. Create/update accepts `{name, description, cover_image, pinned, rules}`. `rules: null` selects manual membership. Smart rules use library filters, including rolling `recent_days`, and must all match. Smart membership changes with the underlying images and intersects with additional gallery filters. A smart collection cannot reference another collection, the trash or a similarity search. Manual membership endpoints reject attempts to edit a smart collection's membership.

## ZIP exports

Owners can download `/api/v1/folders/{id}/archive`, `/api/v1/collections/{id}/archive` and `/api/v1/account/archive`. Folder exports include descendants; smart collection exports evaluate current rules. The account archive includes active image records. Separate `/api/v1/account/export` provides account and organization JSON.

Each ZIP contains actual normalized originals and private owner metadata in `metadata.json`. Logical folder names organize files, and stable image IDs prevent filename collisions. Exports are capped at 500 images and 512 MB, rate-limited and concurrency-limited. Larger libraries must be split by folder/collection. Archives are generated in temporary files, streamed in chunks, and removed on completion or disconnect. They are not stored as additional library uploads.

Public/password-protected folder and collection albums remain part of the sharing work; account-based folder access is implemented separately.

## Bulk image tools

Select images, then open **Bulk tools**. Conversion (PNG/JPG/WebP/GIF) and JPEG compression create new uploads while preserving the normalized originals. Work runs sequentially with resumable chunks, per-file results and a stop-after-current control. Keep the dialog open until completion; a browser refresh cannot reconstruct generated in-memory conversion inputs. Successful operations show actual encoded bytes. Unsupported animation/format combinations fail that file rather than silently flattening it.

Copies retain the source visibility, folder and tags. The tool disables inherited folder defaults to honor that selection, does not copy secure shares/collection memberships, and rounds a retained remaining expiration up to the next hour. Review privacy and expiration when sharing a copy.

Rename accepts `{name}`, `{n}` and `{id}`. The actual file extension remains tied to the encoded format, and IDs/direct URLs stay stable. Names cannot contain path separators or control characters.

**Remove metadata** requires confirmation. It erases retained EXIF/camera data, original source filenames, OCR, palette/similarity data and saved version metadata. Workers cannot repopulate that data afterward, including for newly saved versions. Descriptions/tags can also be cleared. Required dimensions, checksums and storage records remain; image bytes were already stripped of embedded metadata on ingestion. This is irreversible metadata removal, not original-image deletion.
