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

Early development (PHASE 0 / PHASE 1). Research and core daemon implementation
in progress. Not yet released.
