## ⚠️ Repository Moved to bitzzdev Organization

This repository has been moved to the **bitzzdev organization**.

**New location:** https://github.com/bitzzdev/rustedMemory

Please use the organization repository for all future work. This personal repository is kept for reference only.

---


# rustedMemory

rustedMemory is an intelligent Linux resource orchestration engine written in Rust. It reduces unnecessary resource consumption (CPU, GPU, RAM, memory bandwidth, power) for applications on inactive workspaces without interrupting the services those applications provide.

## Core principle

Applications should not need to consume the same resources when they are invisible as when they are actively being used, but their important work must continue uninterrupted.

When an application moves to an inactive workspace, rustedMemory identifies opportunities to reduce resource consumption while preserving audio, networking, downloads, notifications, SSH, language servers, compilers, and other background workloads. Never assume an inactive application is safe to suspend.

## Installation

The fastest way to install rustedMemory is with the curl installer, which always fetches the latest installer from the dev branch:

```sh
curl -fsSL https://raw.githubusercontent.com/bitzzzdev/rustedMemory/dev/scripts/install.sh | sh
```

This installs the `rumd` daemon and the `rum` CLI shim into `$HOME/.local/bin` by default. Add that directory to your PATH if it is not already there.

Select a release channel with `--channel`:

```sh
curl -fsSL https://raw.githubusercontent.com/bitzzzdev/rustedMemory/dev/scripts/install.sh | sh -s -- --channel stable --skip-selection
```

Channels:

- `alpha` - dev branch builds (prerelease)
- `beta` - pre-prod branch builds (prerelease)
- `stable` - prod branch builds (green)

Use `--skip-selection` to skip the interactive channel prompt and require `--channel`. Use `--update` to refresh the installer itself from the dev branch.

## Quick start

1. Install rustedMemory (see Installation above).
2. Start the daemon as a systemd user service:

```sh
systemctl --user enable --now rustedMemory@.service
```

3. Check the daemon's observed state:

```sh
rum status
```

## Configuration

rustedMemory reads TOML configuration. The default file is `config/default.toml`, or pass a path with `--config`. The default profile is `balanced`.

```toml
[general]
enabled = true
log_level = "info"

[hyprland]
enabled = true
monitor_visibility = true

[visual_idle]
enabled = true
background_delay_seconds = 3

[cpu]
enabled = false
background_weight = 50

[memory]
enabled = true
pressure_based = true
proactive_reclaim = false

[protection]
protect_audio = true
protect_network_services = true
protect_terminals = true
protect_development_workloads = true

[notifications]
enabled = true
method = "notify-send"

[profiles]
default = "balanced"
```

Unknown keys are ignored for backward compatibility. See `config/default.toml` for the full commented example.

## CLI

```
rum status        Show the daemon's current observed state
rum policies      Show available optimization levels
rum protect       Show protection command reference
rum profiles      Show available optimization profiles
rum notify-test   Send a test notification through the daemon
rum help          Show available commands
```

## Safety

rustedMemory never automatically terminates applications, never uses SIGSTOP or SIGKILL, never freezes a process tree for an inactive window, never disables networking/audio/notifications/SSH/downloads/servers without explicit authorization, never imposes aggressive memory limits by default, and never optimizes windows that remain visible on another monitor. See docs/safety-model.md.

## Build from source

See docs/build-from-source.md.

## Contributing

See CONTRIBUTING.md.

## License

DPCL-1.0 (Dev Personal & Commercial License). Personal and non-commercial use is free; commercial use requires a separate license from the licensor. See LICENSE.