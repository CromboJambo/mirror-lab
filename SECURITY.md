# Security Policy

## Reporting a vulnerability

Report through GitHub private vulnerability reporting:
<https://github.com/CromboJambo/mirror-lab/security/advisories/new>

Do not open public issues for unfixed vulnerabilities. Private reports are
acknowledged and triaged; disclosure timelines are negotiated with the
reporter rather than imposed.

## Scope

In scope: the Rust crates in this workspace (mirror-log, mirror-logger,
mirror-kernel, mirror-daemon, mirror-query, mirror-guard, mirror-storage,
mirror-wit, mirror-zsession, mirror-log-mcp, mirror-finance) and their
default-feature builds.

Out of scope: findings that require a compromised host; behavior that is the
documented design (the daemon watches whatever filesystem it is pointed at —
that is its job, gated by the execution layer); issues in downstream
consumers' configuration or deployment.

## Dependency security posture

- `cargo audit` runs in CI (`.github/workflows/rust.yml`, job `audit`).
  Accepted risks live in `.cargo/audit.toml`; every ignore carries a written
  justification and is re-reviewed when the blocking upstream changes.
- `Cargo.lock` is tracked, and the reproducible-build job verifies
  manifest/lock consistency on every push.
- Dependabot version updates are configured for the cargo ecosystem
  (`.github/dependabot.yml`).

## Supported versions

Only the latest release of each crate receives fixes. mirror-log 0.1.x is
pre-1.0: no semver guarantees — security fixes land on the current minor.