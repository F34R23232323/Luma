# Branding and appearance

Administrators with `admin:settings` can change application name, description, accent/background colours, login heading/subtitle, footer, HTTPS support/legal/social links and default theme in **Settings → Administration → Application branding**. Changes are live. User accent/theme preferences take precedence over instance defaults.

Upload a logo or favicon as a supported raster image, or a custom WOFF2 font. Assets are public, limited to 2 MiB each, 20 files and 40 MiB total. Raster assets are normalized to PNG (1024 px logo / 128 px favicon bounds); embedded metadata is discarded. WOFF2 headers and declared decompressed size are bounded; the browser validates/loads the actual font. Optional ClamAV scanning also applies. Active assets cannot be deleted, including concurrent select/delete attempts. Unused assets can be removed; previously cached public copies can persist for up to 24 hours.

Assets live in PostgreSQL and are included in database backups. They are separate from private library images. Branding fields are plain text, never arbitrary HTML, scripts or CSS. Custom links must be HTTPS and cannot include credentials.

## Ownership and precedence

1. Built-in defaults are overridden by `config/branding.toml`.
2. With the default `BRANDING_SOURCE=database`, an administrator's saved branding replaces the file defaults. Reset removes that database override and returns to operator defaults; assets remain available.
3. `APP_NAME` and `ACCENT_COLOR`, when present, always override the corresponding fields and lock those controls.
4. `BRANDING_SOURCE=file` disables branding edits/reset in the dashboard and setup wizard. Edit the operator file and restart the API/worker instead.

No automatic write-back to TOML occurs. Account preferences and instance upload/registration policies are database-owned. Deployment settings such as public URL, storage credentials, resource ceilings, scanner and CORS are operator-owned and require restart.

The nine themes are Midnight, AMOLED Black, Arctic, Obsidian, Aurora, Purple Glass, Ocean, Light and System Default. System follows live OS changes. Account appearance controls include accent, interface density, gallery spacing, motion intensity, transparency and background effects. OS reduced-motion preference takes precedence.

Verified: seven real API checks, all-nine-theme browser checks, custom PNG/favicon/WOFF2 loading, public SSR escaping, live login/viewer branding and mobile layout. Full accessibility and physical-device review remains part of release validation.
