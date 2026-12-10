# Security guidance

Luma has not received an independent penetration test or production certification. [TESTING.md](docs/TESTING.md) records verified boundaries; [DEPENDENCIES.md](docs/DEPENDENCIES.md) records remaining advisory/maintenance findings.

## Deployment

Use HTTPS and the exact `PUBLIC_URL`. Keep the API, PostgreSQL, Redis, storage and scanner on private networks. Expose the frontend through your configured proxy. Trust forwarded addresses only from explicit `TRUSTED_PROXIES` CIDRs. Prevent a CDN from serving protected images without origin reauthorization. Delivery domains require DNS ownership verification and are isolated from session cookies and administrative routes.

Registration defaults to disabled. Public, invitation-only and approval-required modes are deliberate administrator choices; configure verified SMTP before requiring email verification. Keep bootstrap passwords, `.env`, `.data`, SXCU keys and backups private. Persist and back up the `auth-key` alongside the database: it encrypts TOTP, share/request capabilities and webhook credentials.

## Implemented boundaries

- Argon2id passwords; random session, API and share tokens stored as hashes. HTTPS cookies use Secure, HttpOnly and SameSite=Lax. Sessions expire and can be revoked; password/security changes invalidate affected sessions.
- TOTP with one-use recovery codes, WebAuthn passkeys, and OIDC authorization-code/PKCE/state/nonce/issuer/audience/signature verification. Scoped personal tokens and upload-only ShareX tokens are distinct from browser sessions.
- Every cookie-authenticated mutation requires the configured Origin. SvelteKit's blanket form-origin guard is disabled solely to allow external ShareX multipart requests through its streaming proxy; the API performs CSRF enforcement. New SvelteKit form actions must enforce equivalent checks. CORS accepts only explicitly configured exact origins, allows bearer clients, and never grants cross-origin cookie credentials.
- Owner/role/scope checks apply before originals, thumbnails, transformed bytes, versions, trash previews or cache/ETag reuse. Visibility, expiry, deletion, account suspension and share restrictions are checked again on delivery. Public and unlisted links are separate from revocable secure grants.
- PostgreSQL queries bind user input and dynamic sorting uses allowlists. Folder moves check ownership, cycles and depth. Resource admission, share counters and storage/account operations use database transactions and separate advisory locks.
- Files and code use a separate private inventory, byte-bounded uploads, existing scanner and quota controls, and hashed expiring share capabilities. Original file bytes are preserved. Code is escaped and never executed; PDF/ZIP downloads cannot render inline. Every content/range request reauthorizes before storage reads. See `docs/FILES.md`.
- Raster signatures are decoded and normalized, metadata is stripped from delivered pixels, and dimensions/frames/encoded bytes are bounded. Optional private EXIF/OCR is owner-only and can be erased. SVG/AVIF/HEIC are rejected. ZIP imports validate names, paths, symlinks, member counts, sizes and compression ratios before bounded extraction to generated paths.
- Multipart, URL fetch and resumable input use bounded disk files. Processing runs in killable child processes with timeouts and concurrency limits; containers have CPU/memory ceilings. Optional ClamAV INSTREAM scanning fails closed on detection or scanner failure.
- Profile-authenticated ShareX MP4 recordings are scanned before FFprobe/FFmpeg, restricted to local self-contained H.264 MOV/MP4 input with external references disabled, and bounded by source dimensions, duration, GIF work limits, output bytes, decoder threads, processor concurrency and timeout. The GIF then uses normal image ingestion and delivery authorization. Keep the OS FFmpeg package current by rebuilding API images. This path does not retain the source MP4; private file uploads still do.
- Remote URL imports and webhook delivery reject non-public targets, resolve and pin approved addresses, reject redirects and use bounded bodies/timeouts. Webhooks carry HMAC signatures, encrypted credentials, durable leases/retries and bounded queue admission.
- Deduplication is owner-scoped or disabled. Online GC only processes queued keys after a grace period and rechecks references under the upload lock. Offline orphan deletion requires an exclusive storage lease, recognized keys and a 48-hour age threshold; foreign/recent keys remain untouched.
- Sensitive account, administration, upload, share, token and deletion actions are audited. Analytics stores no raw IP addresses; it uses daily keyed estimates, hostname-only referrers, configurable retention and optional local country lookup. API logs omit query strings and raw internal errors. Configure proxy logging similarly.
- Svelte escapes text; CSP and other headers cover application/status pages. API errors remain structured JSON. Public branding assets are bounded sanitized raster images or validated WOFF2, not arbitrary executable content. The optional offline shell never caches private APIs or media.

## Practical limits

Publicly accessible, hostile multitenant workloads need capacity planning, load/DoS testing and an independent security review. Decoding and delivery remain bounded buffered operations; thumbnail/cache targets can vary between periodic maintenance passes. Deployment SMTP/OIDC/TLS/CDN, real scanner signatures and production S3 credentials need operator verification. Native client, browser and physical device coverage is listed in the testing record.

An unlisted URL is a capability, not account authentication. Revoking a secure link does not revoke a separate public/unlisted direct URL. An album includes its current and future members according to its rules. Any authorized viewer can save displayed pixels. Redaction is permanent only in the new flattened export; revoke/delete the original if its contents must no longer be shared.

Rust audit retains RUSTSEC-2023-0071 in rsa 0.9.10 through openidconnect 4.1.0. Luma uses public-key verification, not the affected private-key operation. The exact-version review expires on 2026-12-27 and CI then fails until rechecked. It must be revisited immediately if RSA signing/decryption or OIDC usage changes. Two unmaintained dependency warnings also remain visible. No claim of zero Rust advisories is made.

## Reporting

This workspace has no public project security inbox. Report suspected vulnerabilities privately to your deployment administrator with the version, minimal reproduction, expected access boundary and observed behavior. Do not publish credentials, live tokens, private image URLs or personal data.
