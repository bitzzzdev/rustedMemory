# Changelog

## [v0.1.0.20261208.10] - 2026-12-08 - Stable

### Added
- Multi-arch release CI (`.github/workflows/release.yml`): builds x86_64-gnu, aarch64-gnu, armv7-gnueabihf, i686-gnu, and x86_64-musl release binaries on pushes to dev/pre-prod/prod and publishes them as GitHub release assets.
- Smart curl installer (`scripts/install.sh`): installs `rmd` and `rm` from the dev branch, supports `--channel alpha|beta|stable`, `--version`, `--arch`, `--install-dir`, `--skip-selection/-y`, `--update/-u`, `--force`, `--verbose`; self-updates from dev on `--update`.
- Three release branches: `dev` (alpha), `pre-prod` (beta), `prod` (stable).
- `docs/build-from-source.md`, `docs/runbook.md`, `docs/onboarding.md`, `CONTRIBUTING.md`.

### Changed
- README: replaced inline build steps with installation (curl installer), quick start, configuration, CLI reference, safety summary, and links to build-from-source and contributing docs.
- `.cargo/config.toml`: set system cross-compiler linkers for aarch64 and armv7 cross-target builds (rust-lld cannot link foreign-arch objects).
- `.github/workflows/release.yml`: made binary stripping best-effort; added workflow-level `contents: write` permission for release creation.

## [Unreleased]

### Added
- (none yet)

### Changed
- (none yet)

### Fixed
- (none yet)

### Safety (non-negotiable, enforced)
- Never automatically terminate applications.
- Never use SIGSTOP or SIGKILL as an optimization mechanism.
- Never freeze an entire process tree merely because its window is inactive.
- Never disable networking, audio, notifications, SSH, downloads, servers, or background jobs without explicit authorization.
- Never impose aggressive memory limits by default.
- Never optimize windows that remain visible on another monitor.
- Never permanently modify system-wide settings without explicit authorization.
- Never clear Linux page caches simply to display lower RAM utilization.
- High RAM utilization alone must never trigger aggressive optimization.
