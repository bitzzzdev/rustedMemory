# Architecture

rustedMemory is an intelligent Linux resource orchestration engine. It reduces
unnecessary resource consumption (CPU, GPU, RAM, memory bandwidth, power) for
applications on inactive workspaces without interrupting the services those
applications provide.

## Design principles

- **Suspend presentation, not functionality.** Invisible applications keep audio,
  networking, downloads, notifications, SSH, language servers, compilers, and
  other background workloads running.
- **Never assume inactive == safe to suspend.** A window may be invisible but
  computationally active, or computationally idle with a large memory working set.
- **Pressure-guided.** High RAM utilization alone never triggers aggressive
  optimization. CPU, memory, and I/O PSI guide decisions.
- **Reversible and policy-driven.** Every optimization captures original state and
  can be rolled back. Restoration is immediate on activation.
- **Compositor-agnostic core.** The daemon depends on a `CompositorBackend` trait.
  Hyprland IPC is the initial backend; other compositors are additive.
- **Safe Rust.** Unsafe is isolated and justified. Minimal dependencies.

## Module boundaries

```
rustedMemory
|-- rm-core        types, state machine, config, logging, errors
|-- rm-hyprland    Hyprland IPC compositor backend
|-- rm-daemon      daemon lifecycle, poll loop, IPC server
|-- rm-cli         CLI client (rm status, ...)
|-- rm-process     process discovery, trees, cgroup association (future)
|-- rm-presentation visual-idle detection, rendering adapters (future)
|-- rm-cpu         cgroup v2 CPU weight management (future)
|-- rm-memory      memory accounting, PSI, reclaim evaluation (future)
|-- rm-gpu         GPU telemetry (future)
|-- rm-policy      optimization levels, protection rules, profiles (future)
|-- rm-adapters    application-specific adapters (future)
|-- rm-ipc         Unix domain socket IPC protocol (future)
```

Core (`rm-core`) is compositor-agnostic and testable without a running
compositor. Concrete backends implement `CompositorBackend`.

## State machine

Per the `OptimizationState` enum in `rm-core::types`:

```
Active  -> visible, focused
Visible -> visible, not focused
Background -> inactive workspace, not visible
Idle -> background + delay + low activity
Pressure -> background, selected under actual system pressure
Protected -> explicitly protected workload
Exempt -> excluded by user config
Restoring -> returning to normal
```

Transitions are event-driven (workspace switch, focus change, process exit,
pressure signal) and always reconcilable against actual system state.

## Optimization levels

```
LEVEL 0 NORMAL          no optimization
LEVEL 1 VISUAL IDLE     reduce unnecessary visual updates
LEVEL 2 BACKGROUND      safe, reversible CPU scheduling adjustments
LEVEL 3 MEMORY AWARE    pressure-gated memory optimization
LEVEL 4 CRITICAL PRESSURE stronger controls on eligible workloads only
LEVEL 5 EXPLICIT SUSPENSION user-authorized only, never automatic
```

Balanced is the default profile.

## Data flow

1. Hyprland IPC backend polls snapshots (workspaces, clients/windows, monitors).
2. State machine upserts windows/processes, classifies state, reconciles removals.
3. Policy engine evaluates applicable optimization level and protections.
4. Optimization coordinator applies reversible changes (cgroup weight, memory.high,
   adapter-specific controls).
5. Monitoring engine tracks effectiveness (CPU, memory, PSI).
6. Restoration on activation or policy invalidation.

## Safety boundaries (non-negotiable, enforced in code and config)

- No automatic termination (SIGKILL).
- No SIGSTOP / process freeze.
- No whole-process-tree freeze for inactive windows.
- No disabling of networking, audio, notifications, SSH, downloads, servers, jobs.
- No aggressive memory limits by default (`memory.max` never automatic).
- No optimization of windows visible on another monitor.
- No permanent system-wide setting changes without authorization.
- No page-cache clearing to fake lower RAM.

## Configuration

TOML under `config/`. Unknown keys ignored for backward compatibility. Balanced
profile default. See `config/default.toml`.

## IPC

Unix domain socket (`/run/user/1000/rm/daemon.sock`) for the CLI. JSON request/
response. PHASE 1 supports `status` and `help`.
