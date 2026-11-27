# Contributing to Luma

Thanks for helping build a thoughtful home for images. Start with the [README](README.md), [agent guide](AGENTS.md), [feature boundaries](docs/FEATURES.md) and [test guide](docs/TESTING.md).

## Local workflow

1. Fork https://github.com/F34R23232323/Luma and create a descriptive branch from current `main`.
2. Install Node.js 24 and run `npm ci --prefix web`. Use Docker Compose for the API, PostgreSQL and Redis; see the README for the development override.
3. Keep changes focused. Preserve existing data, URLs, authorization checks and configuration ownership. Add a new migration instead of changing a shipped migration.
4. Run `npm run check` and `npm run build`. For Rust changes run `cargo fmt --manifest-path api/Cargo.toml --check` and `cargo test --manifest-path api/Cargo.toml --locked`; run the relevant isolated integration/browser suites too.
5. Update documentation and screenshots when behavior or visible pages change. Preview screenshots use synthetic fixtures and are not evidence of backend correctness.
6. Review `git diff` and `git diff --cached`, commit with an informative message (for example `fix(sharing): enforce expiry before cache reuse`), and push your branch to your fork. Open a pull request describing the problem, behavior change and actual validation.

Maintainers with write access may push completed, validated work to the repository's intended branch when authorized. Never force-push shared history or bypass branch protection. Keep `CHANGELOG.md` current so users can follow changes; create version tags/releases only for deliberate releases.

Do not commit `.env`, runtime TOML, real images/accounts, authentication keys, generated ShareX configurations, backups or test traces. Do not paste them into issues. Use small synthetic fixtures instead.

## Pull requests

Include a concise explanation, relevant issue links, checks that passed, checks you could not run, and screenshots for UI changes. Do not claim deployment, external integrations or security certification from local tests. Small, reviewable changes are easier to maintain.

Security reports follow [SECURITY.md](SECURITY.md). Contributions are distributed under the project's [MIT license](LICENSE); preserve third-party notices.
