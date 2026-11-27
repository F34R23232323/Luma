# Clients, outgoing webhooks and notifications

Open **Integrations → Open API explorer** or `/api-docs`. The explorer loads the instance's OpenAPI document, searches every registered API operation, shows typed parameters/bodies, and sends real same-origin requests. JSON bodies are editable; multipart and binary requests accept a file. Mutations require reviewing an explicit acknowledgement. Results are capped at 1 MiB; use a client for binary downloads. Tokens remain in memory and are excluded from copied examples. Redirects are rejected; use the normal browser sign-in flows for OIDC/passkeys.

The complete route inventory is [API-REFERENCE.md](API-REFERENCE.md); contracts and examples start in [API.md](API.md). Regenerate `api/openapi.json` and the route inventory with `python scripts/api-spec.py`; `--check` fails if either is stale. The generator reads registered Axum extractors and Rust input types. Flexible JSON Value contracts remain open-ended; the feature guides describe their domain validation.

## Personal clients

Create a personal API token in **Settings → Account security**. Use only the necessary scopes, an expiration of 1–365 days and a rate limit of 1–1,000 requests/minute. Role permissions and instance limits still apply. Personal tokens cannot manage account authentication, notifications or administration. ShareX profile tokens are separate, upload-only credentials with live routing defaults.

All supplied clients default to **private** visibility. Unlisted images can be viewed by anyone possessing their URL. A private URL alone does not authorize its recipient. Store tokens in process environments, keep shell history clear of literal secrets and rotate exposed tokens. Downloads are available from the Integrations page and source scripts below.

```sh
export LUMA_URL='https://images.example.com'
export LUMA_TOKEN='your-personal-token'
python3 scripts/luma_client.py screenshot.png --visibility unlisted
```

Python's `Luma(url, token)` provides `upload(path, visibility='private')`, `images(**filters)` and `request(path, method='GET', data=None)`. It uses the standard library, rejects redirects and limits the upload input. Check [the source](../scripts/luma_client.py) for exact argument names. Exceptions include HTTP error details without printing the credential.

```ts
import { Luma } from './luma-client';
const client = new Luma(process.env.LUMA_URL!, process.env.LUMA_TOKEN!);
const result = await client.upload(new Blob([bytes]), 'screenshot.png', 'unlisted');
const library = await client.images({ limit: '10' });
```

The TypeScript client supports browser or modern Node fetch/FormData/Blob. Keep a token in trusted local tools; never embed a personal token into a public website. The compiled TypeScript and Python clients have real isolated upload/listing/scope-error integration coverage in `tests/clients.py`.

PowerShell 7: set `$env:LUMA_URL` / `$env:LUMA_TOKEN`, then `./scripts/upload.ps1 -File screenshot.png -Visibility unlisted`. Linux Flameshot: set the same environment variables, then `./scripts/flameshot-upload.sh`; it invokes `flameshot gui --raw`, uploads a bounded temporary file and removes temporary files on exit. These two scripts require their native application checks; automated HTTP tests do not constitute a Windows ShareX, PowerShell, Flameshot GUI or Discord client verification.

## Outgoing webhooks

Choose **New webhook**, a generic signed JSON receiver or Discord message webhook, events, and optionally a ShareX profile filter. Up to ten endpoints per account are supported. Endpoint URLs and signing secrets are encrypted with the persistent `auth-key`; include that key in protected backups. The full URL is not returned by listing/export APIs. Creation and rotation return a new signing secret once.

Supported events: `upload`, `delete` (move to trash), `quota.warning` (80% storage threshold, at most once per UTC day), `share.created`, `share.expired`, and `moderation`. Revoking a share does not generate `share.expired`. Profile filters follow the image's original upload profile; deleting a profile deletes its filtered webhook, preventing accidental expansion to all sources.

Events are inserted transactionally with the relevant change. Share expiration is discovered by the maintenance worker, normally within about 30 seconds of its next cycle. Generic payloads contain event/event ID/time, image ID, a bounded event detail and byte count. They contain no session credentials, capability links, passwords or image bytes. A receiver still learns activity and image identifiers: configure only trusted receivers.

Discord requires `https://discord.com/api/webhooks/...` or `discordapp.com`. Messages contain text with `allowed_mentions.parse=[]`; they do not publish private image URLs or image embeds. A local receiver verifies the payload shape. Actual Discord API acceptance, rate behavior and client rendering need deployment verification.

### Signature verification

Each request has `X-Luma-Delivery` (stable UUID), `X-Luma-Timestamp` (Unix seconds), and `X-Luma-Signature` (`sha256=<hex>`). Compute HMAC-SHA256 using the signing secret's UTF-8 bytes over `timestamp + '.' + raw_request_body`; compare in constant time. For example:

```python
import hashlib, hmac, time

def verified(secret, timestamp, raw_body, supplied_signature):
    try:
        if abs(time.time() - int(timestamp)) > 300:
            return False
    except (ValueError, TypeError):
        return False
    signed = str(timestamp).encode() + b'.' + raw_body
    expected = 'sha256=' + hmac.new(secret.encode(), signed, hashlib.sha256).hexdigest()
    return hmac.compare_digest(expected, supplied_signature)
```

After verification, atomically deduplicate the delivery UUID in the receiver's own database and return a 2xx acknowledgement. Retries and crash recovery provide **at-least-once**, not exactly-once, delivery. Record deduplication and the intended side effect transactionally. Queued retries use the current signing secret; coordinate rotation with the receiver.

### Delivery behavior and limits

- PostgreSQL persists payload, status, attempts, next attempt, HTTP status and sanitized error. A separate async worker uses `SKIP LOCKED` and a two-minute stale lease.
- 2xx completes. Network errors, HTTP 408/429 and 5xx retry up to six attempts, with 30-second exponential backoff. Other 4xx and redirects fail immediately. Retry-After is not interpreted. Failed/cancelled requests can be manually retried with their existing UUID.
- HTTPS on port 443 only by default. Every send resolves and validates every destination address, pins DNS for that request, rejects private/reserved addresses, disables proxies/redirects, and enforces connection/request/response timeouts and a 32 KiB response limit. Response bodies are not retained.
- Each endpoint admits at most 1,000 pending/running deliveries. Overflow skips new events and increments the visible dropped counter; it does not stall uploads. Manual tests/retries share the queue bound. This is a bounded notification channel, not an unlimited event archive.
- Disabling an endpoint synchronizes admission, cancels pending deliveries and prevents future dispatch. Already dispatched HTTP requests cannot be recalled. Deleting removes the endpoint and history. Suspended/unverified/unapproved owners are not dispatched; pending jobs remain until eligibility returns or the endpoint is deleted.
- Terminal delivery history is retained 30 days. Final failures create an integration notification unless disabled in preferences. Review history after **Send test**; “queued” is not a delivery success claim.

`WEBHOOK_ALLOW_HTTP=true` is an explicit test/operator override permitting public HTTP port 80. Keep it absent in production. The local test stack uses a dedicated internal network with synthetic public address 93.184.216.2 and the alias `receiver.public.test`, plus a separate default-network binding for the loopback-only control port 18055. Test payloads never leave the test fixture. This configuration must not be copied into production networking.

## Notifications

The top-bar bell loads real account notifications; active tabs refresh every 30 seconds. Preferences control upload, share/expiry, security, storage, moderation and integration events. Moderators can opt out of reports to review. Security, storage, moderation, integration and moderator reports default on; uploads/sharing default off. Mark-all-read and individual dismissal are owner-scoped. Disabling a preference affects future notifications and leaves existing history intact.

Notifications are retained for 90 days and bounded to the latest 1,000 per account by maintenance. Webhook metadata/history and notifications appear in account JSON exports; webhook credentials and full endpoint URLs are omitted.
