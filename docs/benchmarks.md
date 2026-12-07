# Benchmarks

## Methodology

Benchmark against an unoptimized baseline. Never invent benchmark results.
Publish reproducible conditions: hardware, kernel version, compositor version,
configuration, measurements.

## Required scenarios

1. Multiple browser windows across workspaces.
2. Browser audio playback in an inactive workspace.
3. VS Code with active language servers.
4. Discord with an ongoing voice call.
5. Terminals running SSH sessions.
6. Active development servers.
7. Background compilation.
8. Memory pressure.
9. Swap activity.
10. Rapid workspace switching.
11. Multiple monitors.
12. Pinned and floating windows.

## Measured metrics

- CPU utilization, GPU utilization, GPU memory
- RSS, PSS, cgroup memory
- Memory PSI, I/O PSI
- Swap activity, refaults
- Workspace switching latency, application restoration latency
- Audio continuity, network continuity
- Daemon overhead

## Comparison conditions

A. Optimization disabled.
B. Monitoring only.
C. Optimization enabled.

Results are recorded here as they are produced; no numbers are claimed until
measured.
