# Onboarding guide for rustedMemory

## Environment setup

1. Clone the repository:

```sh
git clone https://github.com/bitzzzdev/rustedMemory.git
cd rustedMemory
```

2. Install the Rust toolchain (edition 2024, rust-version 1.82).

3. Build and test:

```sh
cargo build
cargo test
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

## Key systems and how they connect

- `rm-core` - domain types (Window, Workspace, Process), state machine, configuration, logging, errors. Compositor-agnostic and testable without a running compositor.
- `rm-hyprland` - Hyprland IPC backend over Unix domain sockets. Polls snapshots of workspaces, clients/windows, and monitors.
- `rm-daemon` - daemon lifecycle, poll loop, IPC Unix socket server for the CLI.
- `rm-cli` - CLI client (`rm status`, `rm policies`, `rm protect`, `rm profiles`, `rm help`).
- `rm-presentation` - visual-idle detection and rendering adapters.
- `rm-policy` - optimization levels, protection rules, profiles, rollback helpers.
- `rm-cpu` - cgroup v2 `cpu.weight` management.
- `rm-memory` - PSI monitoring, smaps_rollup parsing, `memory.high` tracking.
- `rm-gpu` - optional vendor-specific GPU telemetry.
- `rm-adaptive` - battery/thermal-aware policy adjustment.

Data flow:

1. The Hyprland IPC backend polls snapshots.
2. The state machine upserts windows/processes, classifies state, reconciles removals.
3. The policy engine evaluates the applicable optimization level and protections.
4. The optimization coordinator applies reversible changes (cgroup weight, memory.high).
5. Monitoring tracks effectiveness; restoration happens on activation.

## Common tasks

### Add a new optimization policy

Edit `rm-policy` with the policy structure (preconditions, applicability checks, permissions, application method, verification, rollback, logging, tests). Register it in the optimization level it belongs to.

### Add a compositor backend

Implement the `CompositorBackend` trait in `rm-core` (snapshot, event_stream, connected). The daemon depends only on the trait, so new backends are additive.

### Change configuration

Edit `config/default.toml`. Unknown keys are ignored for backward compatibility. The default profile is `balanced`.

## Who to ask for what

- Bug reports and feature requests: open an issue on GitHub at https://github.com/bitzzzdev/rustedMemory/issues
- Build failures: include the cargo version, target triple, and full error output
- Licensing questions: see LICENSE (DPCL-1.0)

## License

DPCL-1.0 (Dev Personal & Commercial License). Personal and non-commercial use is free; commercial use requires a separate license from the licensor. See LICENSE.
