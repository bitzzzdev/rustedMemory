# Changelog

## [Unreleased] - PHASE 6

### Added
- `rm-core`: Domain types (Window, Workspace, Process, ProcessTree,
  OptimizationState, OptimizationLevel, ResourcePressure), state machine with
  event-driven transitions and reconciliation, TOML config loading, logging,
  error types.
- `rm-hyprland`: Hyprland IPC backend over Unix domain sockets, snapshot
  parsing for workspaces/clients/monitors, tolerates text or JSON replies.
- `rm-daemon`: Daemon main loop, config load, backend connect with graceful
  offline degradation, poll loop, IPC Unix socket server for CLI.
- `rm-cli`: CLI client with status, policies, protect, profiles, help commands.
- `rm-presentation`: Visual-idle detection engine, rendering adapters for
  browser/electron/ide/terminal/media/communication/default.
- `rm-policy`: Policy engine with optimization levels, protection rules,
  capture_original/build_applied helpers for rollback.
- `rm-cpu`: cgroup v2 cpu.weight management engine, best-effort, degrades
  gracefully when cgroup write access is unavailable.
- `rm-memory`: PSI monitoring from /proc/pressure/, smaps_rollup parsing,
  memory.high throttle line (never memory.max), working-set tracking.
- `rm-gpu`: Optional vendor-specific GPU telemetry engine with GpuBackend
  trait, DefaultGpuBackend no-op implementation.
- `rm-adaptive`: Battery/thermal-aware dynamic policy adjustment engine,
  reads /sys/class/power_supply/ and /sys/class/thermal/.
- `packaging/systemd/rustedMemory@.service`: systemd user service unit with
  cgroup delegation.
- `docs/`: research, architecture, optimization policies, safety model,
  roadmap, benchmarks, troubleshooting, ADR-001.
- `RULES.md`: Workspace rules covering safety, build/test, configuration,
  branch/push, commit conventions, license.
- `LICENSE`: DPCL-1.0 (Dev Personal & Commercial License).
- `.github/workflows/ci.yml`: GitHub Actions CI (build, test, fmt, clippy)
  on pushes to dev.

### Changed
- README: Updated status to PHASE 6 complete, added architecture table,
  optimization levels, CLI reference, build/packaging instructions.

### Safety (non-negotiable, enforced)
- Never automatically terminate applications.
- Never use SIGSTOP or SIGKILL as an optimization mechanism.
- Never freeze an entire process tree merely because its window is inactive.
- Never disable networking, audio, notifications, SSH, downloads, servers,
  or background jobs without explicit authorization.
- Never impose aggressive memory limits by default.
- Never optimize windows that remain visible on another monitor.
- Never permanently modify system-wide settings without explicit authorization.
- Never clear Linux page caches simply to display lower RAM utilization.
- High RAM utilization alone must never trigger aggressive optimization.
