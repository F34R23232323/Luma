# Delivery domains

The primary application URL remains the sign-in, account management, password-unlock, viewer-page and upload origin. Configure it with `PUBLIC_URL` and the frontend `ORIGIN`. Host-only session cookies never set a parent-domain `Domain` attribute.

Administrators with `admin:domains` can register up to 100 additional hostnames in **Settings → Administration → Delivery domains**. A hostname cannot contain a scheme, port, path, IP address or local/internal suffix. Image domains support `/i/{id}.{format}`, `/img/{id}.{format}` or `/media/{id}.{format}` and `/t/{id}.webp` thumbnails. Short domains support extensionless `/r/{id}` and managed `/s/{alias}` share links. Image IDs and storage objects are unchanged.

1. Point the hostname's A/AAAA records at your reverse proxy. Remove nonworking address records.
2. Publish the generated TXT value at `_luma.<hostname>`. Keep this record for future verification.
3. Choose **Verify DNS**. Verification queries the system resolver for the exact random challenge. UDP replies are matched to the query, and truncated replies fall back to TCP. Operators may set `DNS_RESOLVER=host:port` to a trusted resolver. Never point it at a resolver controlled by an untrusted tenant.
4. Install a valid HTTPS certificate and proxy this hostname to the frontend or API, preserving `Host`. Choose **Check HTTPS** to validate TLS and the instance-specific `/.well-known/luma-domain` response. Redirects to another origin are not accepted. DNS verification and HTTPS health are separate states; a verified domain can be selected before its TLS setup is finished, but its links will only work once HTTPS is configured.
5. Choose the verified domain in a ShareX profile under **Processing and link defaults**. Direct links use image domains; short links use short domains. Viewer links always use the primary application.

Uploaded public/unlisted images use the chosen domain. Private images keep their primary URL. A removed or unverified profile domain falls back to the primary URL for subsequent uploads; existing URLs on that domain stop working. Primary image URLs remain stable. A failed DNS recheck removes trusted status immediately, including for previously cached image requests. DNS ownership does not expire automatically; operators should periodically recheck domains they no longer control and remove them before relinquishing registration.

Delivery hosts accept only GET/HEAD on their configured media paths. They reject account and API management routes and ignore Cookie/Authorization headers. Responses never issue cookies. Password-protected shares, selected-account shares and password-protected albums use the primary origin because their grants depend on host-only cookies. Ordinary capability links can be delivered on a verified host when no password/account gate is needed. Restrictive share and album authorization still runs before variant/cache access.

Both the frontend and API reject unknown Host headers with structured HTTP 421 responses. `X-Forwarded-Host` is not a trust source. Internal backend traffic defaults to the exact authorities `api:8080,localhost:8080,127.0.0.1:8080`; customize the comma-separated `INTERNAL_HOSTS` only for known service authorities. Never use a wildcard or add public delivery domains to that list. Keep the API port private and expose the reverse proxy/frontend. Preserve the external Host header when proxying media.

## Reverse proxy example

For Caddy, after DNS verification:

```caddyfile
images.example.com, short.example.com {
    reverse_proxy web:3000
}
```

For Nginx, use a separate server with your certificate and:

```nginx
location / {
    proxy_pass http://web:3000;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-Proto https;
}
```

Do not cache authorization failures, password gates, private media or share/album grants at a CDN. Luma authorizes every media request before returning cached bytes. Do not configure a CDN rule that overrides its cache headers or bypasses the origin on revoked links.

## Endpoints and verification

`GET /api/v1/domains` lists verified choices for authenticated uploaders. Administrators use `GET/POST /api/v1/admin/domains`, `DELETE /api/v1/admin/domains/{id}`, `POST .../{id}/verify`, and `POST .../{id}/health`. Profile options accept `domain_id` and `url_kind` (`direct`, `viewer`, `short`). SXCU uploads continue to send credentials only to the primary application's upload endpoint.

The isolated test stack includes a controlled TXT resolver, with real UDP and TCP protocol responses. Tests exercise proof mismatches, invalid hostnames, unknown hosts, cookie isolation, actual SXCU routing, short image bytes, HTTPS failures and removal before ETag handling. Live external DNS propagation, certificate issuance, CDN configuration and positive public HTTPS health checks require deployment verification; they are not simulated successes.
