# Administration and moderation

Administration is a separate workspace view. Custom roles control each tool: `admin:users` manages regular accounts and personal API-token oversight; `admin:roles` manages custom roles; `admin:settings` manages database policy; `admin:storage` manages health/cache tools; `admin:jobs` manages the processing queue; `admin:logs` reads audit/application events; `admin:analytics` reads cross-account statistics; and `moderate` reviews content and reports. Administrator accounts have all permissions. Delegated account managers cannot alter elevated roles or revoke their tokens. Personal API tokens cannot access administration endpoints.

## Moderation

Signed-in viewers can report an image they are authorized to access. Reports require an explanation, are rate-limited, and one open report per reporter/image is retained. An inaccessible private image cannot be reported by guessing its ID. Password/selected-account restrictions still apply when reporting a share.

Moderators can search image metadata across accounts and explicitly inspect a preview, including private images. Every inspection is audited; the special preview is never publicly cacheable. Moderation permission does not grant general private delivery access.

Blocking is reversible and preserves the original image ID. It prevents original, thumbnail, transformed, version, share, album and owner-trash-preview delivery before cache checks. Blocked images are omitted from public albums and ZIP exports. Owners cannot undo a moderation block by restoring trash or changing visibility. A reason is required to block, release, dismiss a report or resolve a report by blocking its image. Already transferred files and requests that began before the block cannot be recalled.

## Limits and maintenance

File/environment processing and upload limits are operator-owned ceilings. Admin policy can lower the image size limit without a rebuild. The policy also controls per-account API requests/minute, uploads/minute, daily successful uploads and monthly delivered bytes. Daily/monthly limits of zero mean unlimited; individual account values of zero inherit instance policy. UTC defines reset boundaries. Additional fixed limits protect expensive authentication, archive, remote-import and processing routes.

Successful uploads and saved versions increment daily counters atomically with their database commit. Duplicate reuse does not add an upload. Archive imports can finish partially when a daily limit is reached. Storage quotas include originals, retained versions and trash.

Bandwidth enforcement is independent of optional analytics collection. Per-account counters and limits are serialized with the account row lock. They count image and archive body bytes prepared for delivery, even if a client disconnects; they are not confirmed saves or network-billing measurements. HEAD/304 responses add no body bytes. An exhausted account returns a structured 429. Administrative moderation inspections are separate from normal delivery.

Maintenance mode returns 503 for ordinary library, upload and media requests. Authentication, health and administration routes remain available, and accounts with `admin:settings` can continue working and disable maintenance. Announcements are plain text and appear on the dashboard. Registration, OCR, perceptual hashing and analytics controls apply immediately; file-owned limits require an operator restart after changing configuration.

## Operations and audit

The operations centre shows real PostgreSQL, Redis and object-store connectivity, current inventory, stored bytes, monthly delivery usage, cache size, configured process budgets and the API collector's dropped-observation count. Object-storage health checks require list permission. It does not expose connection strings or object-store credentials.

Clearing the transformation cache affects generated variants only. Admission and clearing share a PostgreSQL advisory lock; only generated 64-character hexadecimal cache files are eligible. Originals remain stored and variants regenerate on demand.

Workers publish heartbeats and the current image job. The queue view filters all pending, running, completed, failed and cancelled jobs. Pending/failed jobs can be cancelled; failed/cancelled jobs can be retried. Running jobs cannot be cancelled through this control. Stale job leases are recovered by the worker. Worker lifecycle and sanitized processing failures appear in the application-events view; full process diagnostics remain in container logs.

Audit events are retained for 365 days and survive account deletion. New moderation, token, job and cache actions record their actor. Database triggers also create minimal transactional records for account privileges/quotas, roles, policy, domains, invitations and API-token changes, so an application exit cannot silently lose the mutation record. These fallback records identify the table and record ID; richer application events identify the actor. Password hashes, token secrets, encrypted credentials and configuration contents are not copied into these records. Audit entries are not editable through the API; database administrators can still alter their own database.

Operational events are retained for 30 days; daily usage rows for 400 days. Heartbeats older than 24 hours are removed. Keep database backups private, and restrict `admin:logs` because moderation explanations can contain personal information.

See `tests/operations.py` and `web/tests/operations.spec.ts` for executable checks. Current verification status is recorded in DEVELOPMENT.md.
