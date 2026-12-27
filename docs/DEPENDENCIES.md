# Dependency review

## Browser MP4 decoding — 2026-12-27

The GIF export worker uses Mediabunny 1.66.8 (MPL-2.0) with a local Blob input and the MP4 reader. The pinned npm dependency adds two DOM type packages. The worker is bundled with the web client. Source and license details are distributed in [the Mediabunny notice](../web/static/licenses/mediabunny.txt). Rebuild the web image with the updated npm lockfile. No API image or database change is needed for this browser optimization.

## Recording runtime dependency — 2026-12-10

The API runtime image now installs Debian's `ffmpeg` package (including `ffprobe`) for bounded ShareX H.264 MP4-to-GIF imports. Native deployments need both executables on PATH. This is an OS package addition; npm and Cargo lockfiles did not change. Rebuild API images to receive distribution security updates. FFmpeg's packaged copyright/license notices remain under `/usr/share/doc/ffmpeg`; package source is available from Debian. The historical npm/Cargo audit below does not cover this OS package or assert its current advisory status.

Reviewed on **2026-11-27** against the supplied lockfiles. This is a dependency advisory check and application reachability review, not an independent security audit.

## Current result

- `npm audit --json`: **zero known vulnerabilities**, including development dependencies.
- Raw `cargo audit --file api/Cargo.lock --json`: **one vulnerability advisory**, RUSTSEC-2023-0071 in `rsa 0.9.10`.
- Two maintenance warnings remain: RUSTSEC-2026-0543 (`chrono 0.4.45`) and RUSTSEC-2026-0542 (`humantime 2.4.0`). These are unmaintained-package notices; this audit does not report a corresponding exploitable defect or patched version for them. Track replacements/upstream maintenance before future releases.

[dependency-audit.json](dependency-audit.json) records exact lockfile hashes, versions and advisory database identity. [rust-audit.json](rust-audit.json) preserves the complete raw Rust report, including the reviewed advisory. No advisory is removed from that report.

## Upgrades applied

The initial Rust lockfile produced 23 vulnerability records. Changes were made through direct parent dependencies and verified through a locked release build and regression tests:

| Dependency | Previous | Current | Reason |
| --- | --- | --- | --- |
| Hickory protocol | 0.24.4 | 0.26.4 | Twelve DNS parsing/validation advisories; Luma uses DNS TXT verification |
| ZIP | 4.6.1 | 9.8.2 | Six archive advisory records; preserve application path/size/ratio guards |
| object_store | 0.12.5 | 0.14.2 | Brings quick-xml 0.41.0, fixing two XML advisories in S3 dependencies |
| SQLx | 0.8.6 | 0.9.1 | Supports patched libsqlite3-sys 0.40.0 in the optional lockfile graph; runtime remains PostgreSQL-only |
| MaxMind DB | 0.24.0 | 0.27.3 | Fixes unsafe mmap API advisory; Luma uses the owned-buffer open_readfile API |

Compatibility changes include the ObjectStoreExt methods, SQLx query-builder types, checked ZIP filenames, GeoIP lookup decoding, and absolute DNS names. DNS response ID, question, opcode and response-code checks remain enforced; actual UDP and TCP fallback tests exercise them. Storage integration tests use a real MinIO server and restic repository.

The earlier frontend upgrade removed framework/cookie advisories by moving to SvelteKit 3.4.1, adapter-node 6.0.6, vite-plugin-svelte 7.3.2, Svelte 5.59.2, Vite 8.4.0 and TypeScript 6.0.3. Both lockfiles are included; Docker and npm use locked installs.

## Remaining RSA advisory and bounded review

[RUSTSEC-2023-0071](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) concerns timing leakage during RSA private-key operations. The available patched major release is RSA 0.10; the published `openidconnect 4.1.0` manifest still requires RSA 0.9 and has no feature to remove that dependency.

Luma's `api/src/oidc.rs` is an OIDC relying party. It exchanges an authorization code, obtains the provider's ID token, and verifies claims with `client.id_token_verifier()` and `id_token.claims(...)`. The upstream `CoreJsonWebKey::verify_signature` path uses a public key. Luma never constructs `CoreRsaPrivateSigningKey`, imports an RSA private key, signs ID tokens or decrypts RSA ciphertext. Symmetric encryption of application secrets uses AES-GCM in `identity.rs`, independently of RSA. Optional SQLx MySQL/SQLite packages can appear in the lockfile, but application features enable PostgreSQL only.

This supports a **not-reachable-in-the-current-application** disposition for the reported private-key operation. It is not a claim that RSA 0.9.10 has been patched. [dependency-policy.json](dependency-policy.json) reviews only that exact advisory/package/version, until **2026-12-27**. CI retains the raw report and fails on any other vulnerability or an expired review. Reassess immediately if OIDC dependencies or any RSA/signing/decryption behavior changes; upgrade once a compatible upstream OIDC release supports RSA 0.10.

## Reproduce and maintain

```sh
cd web && npm ci && npm audit --json
cd ..
cargo install cargo-audit --locked
# A nonzero exit is expected while the raw RSA advisory remains present.
cargo audit --file api/Cargo.lock --json > /tmp/luma-rust-audit.json
python3 scripts/check-rust-audit.py /tmp/luma-rust-audit.json
```

The supplied GitHub workflow scans on pushes, pull requests and every Monday, preserving the raw Rust report as an artifact. The workflow is provided and its component commands were run locally; a hosted GitHub Actions execution requires pushing this source to a repository. Do not publish browser traces, generated test credentials or `.data` as CI artifacts.
