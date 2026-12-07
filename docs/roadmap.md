# Roadmap

## PHASE 0: RESEARCH (complete)
- Research Hyprland IPC, Wayland frame callbacks, Linux cgroup v2, PSI.
- Document architecture decisions.
- Define baseline benchmark methodology.

## PHASE 1: CORE DAEMON (in progress)
- Rust workspace initialized (edition 2024).
- Daemon lifecycle, Hyprland IPC listener, window/process discovery.
- Workspace state tracking, configuration, logging.
- CLI status command over Unix domain socket IPC.
- Integration tests.
- Observe-only: no optimizations applied.

## PHASE 2: PRESENTATION ENGINE
- Identify genuinely invisible windows (inactive workspace, not on any monitor).
- Investigate compositor frame scheduling; least-invasive rendering optimization.
- Optional compositor integration if required.
- Test application service continuity (audio, network, downloads).
- Immediate restoration on activation.
- Benchmark CPU and GPU effects.

## PHASE 3: CPU ENGINE
- Process activity monitoring.
- cgroup v2 integration (cpu.weight).
- Safe background scheduling; protect active background workloads.
- Benchmark responsiveness.

## PHASE 4: MEMORY ENGINE
- Memory accounting (RSS, PSS, smaps_rollup).
- PSI integration.
- Working-set tracking.
- Reclaim opportunity analysis; conservative reclaim (memory.high only).
- Refault and swap effect measurement.
- Test under actual memory pressure.

## PHASE 5: GPU AND ADAPTERS
- GPU telemetry (AMD, Intel, NVIDIA optional backends).
- Application adapters (Chromium, Firefox, VS Code, Electron, Discord, Spotify,
  terminals).
- Background animation policies.

## PHASE 6: ADAPTIVE INTELLIGENCE
- Dynamic policies, battery and thermal awareness.
- Application behavior profiles.
- Optional predictive restoration.

## PHASE 7: RELEASE
- Complete CLI, optional TUI.
- Packaging (systemd user service unit).
- Documentation, benchmarks, testing across systems.
- First stable release.
