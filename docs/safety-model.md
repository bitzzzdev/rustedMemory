# Safety Model

## Non-negotiable rules (enforced)

1. Never automatically terminate applications.
2. Never use SIGSTOP or SIGKILL as an optimization mechanism.
3. Never freeze an entire process tree merely because its window is inactive.
4. Never disable networking, audio, notifications, SSH, downloads, servers, or
   background jobs without explicit application-specific support and user
   authorization.
5. Never impose aggressive memory limits by default.
6. Never optimize windows that remain visible on another monitor.
7. Never permanently modify system-wide settings without explicit authorization.
8. Never clear Linux page caches simply to display lower RAM utilization.
9. High RAM utilization alone must never trigger aggressive optimization.

## Permission model

- Observing Hyprland IPC, /proc, /proc/PID/smaps_rollup, /proc/pressure: no
  special privileges.
- Writing cgroup v2 files (cpu.weight, memory.high): requires ownership or
  delegation of the cgroup subtree (systemd user service with Delegate=yes) or
  root.
- The daemon runs as a systemd user service; cgroup writes are attempted
  gracefully and degrade when permissions are absent.

## Failure modes and rollback

- cgroup write denied → log Permission error, skip optimization, continue
  observing.
- Hyprland socket absent → offline mode, report backend unavailable.
- Process exit during optimization → reconcile rolls back the optimization.
- Daemon shutdown → all applied optimizations are rolled back (original state
  restored).
- Crash → on restart, state is reconciled against live system; stale
  optimizations are rolled back.

## Reversibility

Every applied optimization captures `OriginalState` (original cpu.weight,
memory.high, adapter state). Rollback restores these. The state machine marks
targets as `Restoring` during rollback and returns them to normal on activation.

## What rustedMemory does NOT do

- No automatic process suspension or termination.
- No RAM cleaning / page-cache clearing.
- No memory.max hard limits by default.
- No system-wide setting changes without authorization.
- No optimization of visible, pinned, special, floating, or fullscreen windows.
