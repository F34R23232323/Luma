# Sharing controls

An image’s public/unlisted/private setting governs its ordinary URL. A share link is a separate, revocable capability. Restrictions on a share do not make an otherwise public image private. Choose Private when access should require a protected link. Anyone holding an unlisted URL can open it.

Create links from the viewer’s Share tab. The dialog supports an optional password, selected existing accounts, expiration, a custom alias, image-request/download limits, retained metadata and description disclosure, original download permission and transformation permission. Selected recipients must sign in, and a configured password is also required. Passwords use Argon2id and have the same 12–128 character limits as account passwords.

Successful password entry sets a host-only HttpOnly/SameSite=Lax cookie for that individual share. It lasts at most 24 hours and uses Secure on HTTPS. Its random value is stored only as a hash. Every request still validates the live share, parent image, account status, expiration and membership before serving original, thumbnail, transformed, versioned or cached bytes. Revocation removes password grants. A previously cached ETag cannot bypass these checks.

The image-request limit counts successful image responses, including downloads. It is not a unique-human count. Owner previews, thumbnails, metadata requests and `304` responses do not increment it. Counter admission is atomic, so concurrent requests cannot exceed the limit. Once exhausted, the link returns `410`. Download limits apply when `download=true`; a browser’s ability to save displayed pixels cannot be prevented by these settings.

Disabling original downloads provides generated previews up to 1280 pixels and denies attachment downloads. Disabling transformations denies custom transformations while allowing the normal preview and standard thumbnail. Owners retain access to their originals independently of a share’s restrictions. Versions inherit these same rules.

Basic dimensions, MIME type and size remain available for displaying the shared image. Retained metadata—including camera details, original filename and potentially location—is included only when the owner explicitly enables metadata sharing. Descriptions have a separate control. Public viewer HTML uses `private, no-store` caching; password gates do not expose image Open Graph metadata before authorization.

## API

`POST /api/v1/shares` accepts `image_id`, `label`, `expires_hours` (1–8760 or null), `password`, `users` (up to 100 verified account emails), `max_views`, `max_downloads` (positive integers or null), `show_metadata`, `show_description`, `allow_original`, `allow_transform` and `alias`. Empty optional passwords and aliases are allowed. An omitted alias receives a random value; custom aliases use 3–64 lowercase letters, digits, hyphens and underscores.

The response includes `id`, `url`, `viewer_url`, `short_url` and `alias`. Direct URLs return image bytes; `/s/{alias}` is a short direct URL with the same authorization. A protected short direct link returns a structured authentication error until the browser has access; use `viewer_url` for a friendly password/sign-in page. Password/account-restricted links cannot be anonymously embedded in third-party chat applications.

`GET /api/v1/shares` lists owned links with counters and policy flags, excluding password hashes, token hashes and encrypted capability values. `DELETE /api/v1/shares/{id}` revokes a link. The random capability is hashed for lookup and encrypted at rest only to support aliases and QR generation; it is never returned by the management list. Custom aliases are themselves access links and may be guessable, so use a password for sensitive content.

`GET /api/v1/public/share?share={capability}` exposes only gate requirements and the share identifier. `POST /api/v1/public/share/unlock` accepts `share` and `password`, requires the application Origin and applies a per-link attempt limit. It does not bypass selected-account restrictions.

`GET /api/v1/shares/{id}/qr` returns an owner-authorized SVG QR code for the viewer URL. The SVG is generated entirely by the QR encoder; uploaded SVG remains rejected. QR files contain the share capability, so treat them as the link itself. Revocation and expiration still apply after downloading a QR code. Physical phone scanning remains a deployment/device check.

The viewer can copy direct, viewer, short, thumbnail, Markdown, HTML, BBCode, linked-image embed and responsive `<picture>` markup. Responsive sources request smaller variants; those requests require transformation permission. Shared links lists counters, protection status and aliases, and provides revocation and QR download controls.

Verified delivery domains are being tested separately. See `DOMAINS.md` for their deployment requirements.

## Albums

Owners can publish a folder (including descendants) or a manual/smart collection through a public or password-protected album. Password gates reveal no album title, description or images until unlocked. Membership is evaluated on each request, including cached originals, variants, thumbnails and versions. Moving/removing an image, changing a smart rule, deleting the source or revoking the album removes access immediately. An explicitly selected owned cover grants access to that cover even when outside the album. Retained camera metadata is not exposed in the album response.

Albums use 60-image pages, a current-page slideshow, mobile layouts and authenticated original downloads. Password cookies are host-only, HttpOnly, SameSite=Lax, Secure on HTTPS and expire after 24 hours. Manage links in Shared links; create them from folder/collection cards. Endpoints: GET/POST `/api/v1/albums`, DELETE `/api/v1/albums/{id}`, GET `/api/v1/public/albums/{alias}?page=0`, POST `/api/v1/public/albums/{alias}/unlock`. `?album=alias` on media URLs carries the album grant.
