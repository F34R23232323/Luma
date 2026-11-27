# Accounts and access

Account policies are stored in PostgreSQL and managed in **Administration → Registration & account policies**. Registration defaults to disabled. Public, invitation-only and approval-required modes are available. New installations require email verification by default; SMTP must be configured before enabling verified registration. Administrators may explicitly disable email verification for a private deployment.

SMTP is configured using `SMTP_HOST`, `SMTP_PORT` (normally 587), `SMTP_FROM`, `SMTP_USER`, and `SMTP_PASSWORD`. Delivery uses STARTTLS. Verification and recovery messages are queued durably, encrypted at rest, retried up to five times, and removed after delivery. The private `MAIL_MODE=file` option is used **only in the isolated test Compose override**. It writes test messages to `/data/mail`; never expose that directory or enable this mode for actual users.

Verification and reset links expire after 30 minutes and are single-use. Tokens travel in URL fragments, are removed from browser history by the account page, and are submitted to the API through same-origin requests. Password recovery revokes sessions and personal API tokens. Existing TOTP is retained and remains necessary at the next password sign-in. Administrators can approve new accounts, suspend accounts, assign roles, and set quotas. Suspension and approval changes apply to authentication and media delivery immediately.

## Two-factor authentication and passkeys

**Settings → Account** contains authenticator enrollment, QR/manual secrets, recovery codes, passkeys and login history. TOTP accepts a one-step clock difference in either direction and records the exact accepted time step to reject replay. Ten recovery codes are shown once, stored as hashes and consumed atomically. Regenerating recovery codes invalidates the prior set. Enabling TOTP revokes other active sessions.

The WebAuthn relying-party ID and origin derive from `PUBLIC_URL`. Passkeys require HTTPS or a supported browser on localhost. Registration requires the current password and an authenticated session. Challenges are server-side, expire after five minutes and are consumed once; authenticator signatures, origin, relying-party ID and user verification are checked by `webauthn-rs`. Changing the public hostname changes the relying-party identity and requires registering passkeys for the new hostname.

The `/data/auth-key` file encrypts TOTP secrets, pending OIDC flow secrets and queued email messages. It is generated with private permissions and **must accompany the database backup**. The supplied local backup script includes it. Losing or replacing it prevents decryption of existing records. Keep the key and backups private; do not commit them.

## OIDC

Configure `OIDC_ISSUER`, `OIDC_CLIENT_ID`, and `OIDC_CLIENT_SECRET` in the environment, and register this exact redirect URL with the identity provider:

```text
https://your-public-host/api/v1/auth/oidc/callback
```

Discovery requires HTTPS. HTTP is permitted only when `OIDC_ALLOW_HTTP=true`, which is explicitly set for the local test provider and should not be enabled for a public provider. The authorization code flow uses PKCE, a browser-bound state cookie, a single-use Redis record and a nonce. ID token signatures, issuer/audience/expiry, nonce, verified email and optional access-token hash are validated. HTTP redirects are disabled during discovery/token requests.

An email match never silently links a new identity to an existing account. Sign in using the existing account and use **Account → Link provider**, confirming the current password. Public/approval registration policies permit provisioning a new identity; disabled or invitation-only registration requires an existing linked account. Enabled local TOTP is also required after OIDC sign-in. Passkeys satisfy their separate user-verifying authentication flow.

## Roles and API tokens

Built-in administrator, moderator and user roles cannot be changed. Administrators can define custom roles from named permissions and assign them to accounts. Delegated account managers cannot elevate accounts beyond the regular user role. An administrator cannot remove their own administrative access, and the last active administrator cannot delete their account.

Personal API tokens are separate from ShareX upload profiles. Tokens have selected resource scopes, a 1–365 day expiration and a 1–1,000 request/minute Redis limit. The full secret is returned once; only its hash is stored. API tokens inherit their owner's role and status and cannot manage authentication, account security or administration. Scope and owner authorization checks apply before delivering media or modifying records. Revocation takes effect immediately.

Use `Authorization: Bearer luma_pat_…` for personal tokens. ShareX tokens retain their existing upload-only contract. Cookie-authenticated writes require the configured Origin; scoped bearer requests do not rely on cookies and do not require a browser Origin.

Profile changes, metadata export and account deletion are in Settings. Deletion requires the current password, a TOTP/recovery code when enabled, and the exact email as confirmation. Account removal revokes all access and queues known image objects for delayed garbage collection. The currently implemented JSON data export contains metadata; archive exports and remaining account conveniences are tracked in DEVELOPMENT.md.

## Trusted devices

Sessions show a user-assigned device name, last activity and expiration. Editing a name or trusted marker requires the current password. The marker records that the user recognizes the session; it does not bypass two-factor authentication or extend its lifetime. Activity writes are coalesced to five-minute intervals. Role-restricted accounts open an allowed screen and do not load forbidden gallery data.
