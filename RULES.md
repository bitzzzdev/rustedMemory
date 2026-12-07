# Workspace rules

## Project identity
- rustedMemory is an intelligent Linux resource orchestration engine written in Rust.
- Target environment: Linux running Hyprland on Wayland, architecture designed to support other compositors through optional backends.
- Daemon runs as a systemd user service; exposes a Unix domain socket IPC plus a CLI client.

## Core principle
- Applications should not consume the same resources when invisible as when actively used, but their important work must continue uninterrupted.

## Safety rules (non-negotiable)
- Never automatically terminate applications.
- Never use SIGSTOP or SIGKILL as an optimization mechanism.
- Never freeze an entire process tree merely because its window is inactive.
- Never disable networking, audio, notifications, SSH, downloads, servers, or background jobs without explicit application-specific support and user authorization.
- Never impose aggressive memory limits by default.
- Never optimize windows that remain visible on another monitor.
- Never permanently modify system-wide settings without explicit authorization.
- Never clear Linux page caches simply to display lower RAM utilization.
- High RAM utilization alone must never trigger aggressive optimization.

## Code style
- Safe Rust wherever possible; isolate unavoidable unsafe code and document its justification.
- Minimize daemon dependencies and resource overhead; prefer Linux-native mechanisms.
- Avoid heavyweight frameworks in the core daemon.
- Every optimization must have a measurable purpose.
- Add regression tests for defects.
- Never remove a failing feature or test merely to make the build pass.

## Build and test
- Cargo workspace, edition 2024, rust-version 1.82.
- Run `cargo build` and `cargo test` before committing.
- All builds, installs, tests, type checks, lint checks, and runtime checks run in GitHub Actions on dev, never locally.

## Configuration
- TOML configuration under `config/`.
- Configuration is intentionally minimal and backward-compatible; unknown keys are ignored.
- Balanced profile is the default.

## Branch and push
- Push to the `dev` branch first.
- Only push to a production branch when explicitly authorized and required CI passes for the exact commit.
- Do not push commits, publish releases, or change production branches without explicit authorization.

## Commit conventions
- Context-rich commits: Why, Changes, Decisions, Gotchas, Verified, Status, Next, Refs.
- No emoji, no em dashes, no AI filler.
- One logical change per commit.

## License
- DPCL-1.0 (Dev Personal & Commercial License). Personal and non-commercial use is free; commercial use requires a separate license.
