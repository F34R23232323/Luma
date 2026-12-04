# Luma API v1

Management endpoints accept `luma_session` (HttpOnly cookie) or a scoped personal API token where supported. Session mutations require `Origin: <PUBLIC_URL>`. Personal tokens use `Authorization: Bearer luma_pat_…`, expire after 1–365 days, and cannot manage account authentication or administration. ShareX profile bearer tokens are accepted only by `/api/v1/upload` and use the profile's server-side defaults. API responses never return token hashes. Secrets are returned once on create/rotate.

Errors are JSON: `{"success":false,"error":"Human-readable message"}`. Status codes use 400 validation, 401 unauthenticated, 403 origin/password failure, 404 inaccessible/missing, 409 conflict, 413 size/quota, 415 decoding/format, 422 malformed typed input, 429 rate limit and 500/503 internal/unavailable. Inaccessible private images deliberately look missing.

| Method | Route | Contract |
| --- | --- | --- |
| GET/POST | `/files` | Private file inventory and multipart file/code uploads; [Files & Code contract](FILES.md) |
| GET/DELETE | `/files/:id` | Owner/capability metadata read or owner permanent deletion |
| GET/HEAD | `/files/:id/content` | Authorized original, single byte ranges, optional `token` and `download` |
| POST/DELETE | `/files/:id/share` | Create/rotate `{days:1..365}` or revoke an owned file capability |
| GET | `/auth/status` | Initialized state, application branding and upload bound |
| POST | `/auth/setup` | `{name,email,password,setup_token}`; first account only |
| POST | `/auth/login` | `{email,password}`; sets a session cookie |
| POST | `/auth/logout` | Revokes current session |
| GET | `/auth/me` | Current account and preferences |
| GET | `/auth/sessions` | Owned active sessions, current flag, creation/expiry |
| DELETE | `/auth/sessions/:id` | Revokes the specified owned session |
| POST | `/auth/password` | `{current_password,new_password}`; revokes other sessions |
| PATCH | `/settings` | JSON object of user preferences, max 8192 serialized bytes |
| POST | `/upload` | `multipart/form-data`, one `file`; query `folder`, `collection`, `visibility` for session uploads |
| GET | `/images` | Paginated image records; `q`, `folder`, `collection`, `favorite`, `trash`, `sort`, `format`, `visibility`, `source`, `page`, `limit` |
| GET/PATCH/DELETE | `/images/:id` | Read/update/soft-delete own image |
| GET | `/images/:id/preview` | Owner-only original preview, including trash; never a public delivery bypass |
| DELETE | `/trash` | Permanently delete own trashed image records; unreferenced object GC is delayed |
| GET/POST | `/folders` | List or create `{name,parent_id?,color?}` |
| PATCH/DELETE | `/folders/:id` | Rename/reparent `{name,parent_id}` or delete; child/profile references prevent deletion |
| GET/POST | `/collections` | List or create `{name,description?}` |
| DELETE | `/collections/:id` | Delete owned collection; member images remain |
| POST | `/collections/:id/images` | `{image_ids,remove?}`, up to 100 owned images |
| GET/POST | `/profiles` | List or create upload profiles |
| PATCH/DELETE | `/profiles/:id` | Update profile or revoke its upload token |
| POST | `/profiles/:id/rotate` | Replace token and return a fresh SXCU object |
| GET/POST | `/shares` | List grants or create `{image_id,label?,expires_hours?}` |
| DELETE | `/shares/:id` | Revoke a grant |
| GET | `/stats` | Summary, 30 daily buckets, formats, sources and recent activity |
| GET | `/health` | Database/Redis readiness, no credentials |
| GET | `/admin` | Admin-only accounts/job counts/failures |
| POST | `/admin/users` | Admin creates `{name,email,password,role: 'user'|'admin'}` |
| PATCH | `/admin/users/:id` | Admin changes `{quota?,disabled?}`; cannot suspend self |
| POST | `/admin/retry` | Admin requeues failed jobs; audited |
| GET | `/public/:id` | Authorized viewer metadata with sensitive fields omitted; optional share token |
| GET | `/openapi.json` | Complete registered API route and typed-input inventory |

All routes above are prefixed `/api/v1`. This table is an introduction; the complete inventory is [API-REFERENCE.md](API-REFERENCE.md), with typed request schemas in `/api/v1/openapi.json` and a real request explorer at `/api-docs`. Image pagination is zero-based, defaults to 60 and caps at 100; other lists document their own page size. Sorting and advanced search are documented in [LIBRARY.md](LIBRARY.md).

Image PATCH fields: `title`, `description`, `tags`, `visibility`, `favorite`, `folder_id`, `clear_folder`, `restore`. Tags are max 30 entries × 40 characters; title is 180; description 4000.

Profile fields: `name`, `folder_id`, `collection_id`, `visibility`, `tags`, `date_routing` (`none|year|month|day`), `expires_hours` (null or 1–8760). Tokens use current profile routing even if the SXCU was exported before the destination changed. Explicit upload query fields cannot override bearer-profile routing.

## Upload response

```json
{
  "success": true,
  "id": "random-24-character-hex-id",
  "url": "https://images.example.com/i/id.png",
  "viewer_url": "https://images.example.com/view/id",
  "thumbnail_url": "https://images.example.com/t/id.webp",
  "deletion_url": null,
  "filename": "screenshot.png",
  "folder": "Screenshots",
  "size": 284721,
  "width": 1920,
  "height": 1080
}
```

This is a schema example, not recorded analytics. Private upload URLs require authorization; choose unlisted/public for unauthenticated embedded use. `folder` is the immediate destination name (not a leaked filesystem path).

## Direct delivery and transformations

`GET /i/:id.:ext` returns image bytes. `GET /t/:id.webp` returns a generated thumbnail; animated GIF thumbnails reuse GIF bytes and report `image/gif`. `GET /view/:id` is the HTML viewer. Never confuse viewer links with the direct URL used for embeds.

Parameters:

| Parameter | Accepted values |
| --- | --- |
| `w`, `h` | 1–8192, requested output ≤16 MP |
| `fit` | `contain` (default), `cover`, `fill`, `pad` |
| `format` | `png`, `jpg`, `webp`, `gif`; overrides extension |
| `quality` | 1–100, JPEG encoder only; WebP/PNG are lossless |
| `filter` | `original`, `dramatic`, `noir`, `sepia`, `warm`, `cool`, `vivid`, `fade`, `cinematic`, `vintage`, `retro`, `matte`, `contrast`, `glow` |
| `blur` | 0–20 |
| `brightness`, `contrast` | -100–100 |
| `rotate` | 0, 90, 180, 270 |
| `flip` | `horizontal`, `vertical`, `both` |
| `discord` | `true` encodes a static source as two identical looping GIF frames; no added motion |
| `share` | Secret capability token from an active share grant |
| `download` | `true` adds safe attachment disposition and counts a download |

Examples: `/i/id.jpg?w=800`, `/i/id.png?w=800&h=600&fit=cover&filter=noir`, `/i/id.gif`, `/i/id.gif?discord=true`. Unknown transform parameters are rejected. Variants have the same authorization, expiry and deletion checks as originals. Unsupported animation transforms return an error rather than silently flattening the animation.

ETags are checked only after access checks. Delivery responses require revalidation; an external CDN must not override this policy. Direct response counters include previews/thumbnails and are HTTP requests, not unique human views.

## Extended contracts

- [Accounts](ACCOUNTS.md): registration, verification, MFA/passkeys/OIDC, roles, sessions, tokens and export.
- [Uploads](UPLOADS.md): resumable chunk offsets, URL/ZIP ingestion, defaults and ShareX routing.
- [Library](LIBRARY.md): filters, tags, saved searches, folders, permissions, smart collections and versions.
- [Processing](PROCESSING.md): the complete transform parameter set, animations, budgets and cache behavior.
- [Sharing](SHARING.md): restricted shares, password unlock, counters, aliases, albums and QR.
- [Domains](DOMAINS.md): trusted hosts, challenges, health checks and delivery patterns.
- [Analytics](ANALYTICS.md): scopes, periods, comparisons and privacy semantics.
- [Administration](ADMINISTRATION.md): policy, quotas, moderation, workers, tokens and audit controls.
- [Integrations](INTEGRATIONS.md): client examples, webhooks/signatures/retries and notifications.

`PATCH /admin/policy` accepts the **complete** policy object; omitted fields take defaults. Read the current object, change desired fields, then submit it. It is not a sparse patch. `PATCH /settings` is a merge of personal preferences.

## Cross-origin API clients

`CORS_ORIGINS` is a comma-separated list of exact HTTP(S) origins, or use `security.cors_origins` in TOML. There is no wildcard. Preflight permits the supported API methods and Authorization/Content-Type/Upload-Offset/If-None-Match headers. Response exposure includes ETag, Content-Disposition, Retry-After and Upload-Offset. Cross-origin cookie credentials are never enabled; browser clients use scoped bearer tokens. Cookie writes still require the application's own exact Origin. Structured framework errors preserve CORS and Allow headers.
