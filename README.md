# rustedMemory

An intelligent Linux resource orchestration engine written in Rust.

rustedMemory reduces unnecessary resource consumption across CPU, GPU, RAM,
memory bandwidth, and power without interrupting the services applications
provide. It is inspired by Chromium's background-tab lifecycle management,
applied at the desktop application and process level.

## Core principle

Applications should not need to consume the same resources when they are
invisible as when they are actively being used, but their important work must
continue uninterrupted.

When an application moves to an inactive workspace, rustedMemory identifies
opportunities to reduce resource consumption while preserving audio,
networking, downloads, notifications, SSH, language servers, compilers, and
other background workloads. Never assume an inactive application is safe to
suspend.

## Target environment

Linux running Hyprland on Wayland, with an architecture designed to support
other compositors through optional backends. The daemon runs as a systemd user
service and exposes a Unix domain socket IPC plus a CLI client.

## Non-negotiable safety rules

- Never automatically terminate applications.
- Never use SIGSTOP or SIGKILL as an optimization mechanism.
- Never freeze an entire process tree merely because its window is inactive.
- Never disable networking, audio, notifications, SSH, downloads, servers, or background jobs without explicit application-specific support and user authorization.
- Never impose aggressive memory limits by default.
- Never optimize windows that remain visible on another monitor.
- Never permanently modify system-wide settings without explicit authorization.
- Never clear Linux page caches simply to display lower RAM utilization.
- High RAM utilization alone must never trigger aggressive optimization.

## License

DPCL-1.0 (Dev Personal & Commercial License). Personal and non-commercial use
is free. Commercial use requires a separate license from the licensor. See
LICENSE.

## Status

PHASE 6 complete (adaptive intelligence). PHASE 1-6 implemented and verified
on GitHub Actions. Not yet released.

## Architecture

rustedMemory is a modular Rust workspace:

| Crate | Purpose |
|---|---|
| `rm-core` | Domain types, state machine, configuration, logging, errors |
| `rm-hyprland` | Hyprland IPC compositor backend |
| `rm-daemon` | Daemon lifecycle, poll loop, IPC server |
| `rm-cli` | CLI client (`rm status`, `rm policies`, `rm protect`, `rm profiles`) |
| `rm-presentation` | Visual-idle detection, rendering adapters |
| `rm-policy` | Optimization levels, protection rules, profiles |
| `rm-cpu` | cgroup v2 cpu.weight management |
| `rm-memory` | PSI monitoring, memory.high, working-set tracking |
| `rm-gpu` | Optional vendor-specific GPU telemetry |
| `rm-adaptive` | Battery/thermal-aware dynamic policy adjustment |

## Optimization levels

| Level | Name | Behavior |
|---|---|---|
| 0 | NORMAL | No optimization |
| 1 | VISUAL IDLE | Reduce unnecessary visual updates |
| 2 | BACKGROUND | Safe, reversible CPU scheduling adjustments |
| 3 | MEMORY AWARE | Pressure-gated memory optimization |
| 4 | CRITICAL PRESSURE | Stronger controls on eligible workloads only |
| 5 | EXPLICIT SUSPENSION | User-authorized only, never automatic |

Balanced profile is the default.

## CLI

```
rm status        Show the daemon's current observed state
rm policies      Show available optimization levels
rm protect       Show protection command reference
rm profiles      Show available optimization profiles
rm help          Show available commands
```

## Building

```bash
cargo build --release
```

## Packaging

A systemd user service unit is provided at
`packaging/systemd/rustedMemory@.service`. The service requires a delegated
cgroup subtree (`Delegate=yes`) to write `cpu.weight` and `memory.high`.
