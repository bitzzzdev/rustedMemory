# Optimization Policies

## Policy structure

Every policy defines:
- Preconditions (when it may apply)
- Applicability checks (which windows/processes)
- Required permissions
- Original state capture
- Application method
- Verification
- Rollback
- Logging
- Tests

## LEVEL 1: VISUAL IDLE

Applies to windows on inactive workspaces, not visible on any monitor, not
pinned/special/floating/fullscreen.

- Precondition: window classified Background by state machine.
- Applicability: visible == false on all monitors, pinned == false, special ==
  false, fullscreen == false.
- Permissions: none (observation only); cgroup write if adjusting scheduling.
- Method: application adapter visual-idle hint where supported; otherwise
  observation-only in MVP.
- Verification: no frame-rate/rendering claim without measurement.
- Rollback: clear adapter hint, restore scheduling.

## LEVEL 2: BACKGROUND

Applies safe, reversible CPU scheduling adjustments to background processes.

- Precondition: process in Background or Idle state; not protected.
- Applicability: background workloads without important_background flag.
- Permissions: cgroup v2 subtree write (delegated user cgroup) or root.
- Method: reduce `cpu.weight` toward background value (e.g. 20–50). Never
  `cpu.max` by default.
- Verification: measure CPU utilization before/after; confirm background work
  (audio, compiles, downloads) continues.
- Rollback: restore original `cpu.weight`.

## LEVEL 3: MEMORY AWARE

Applies memory optimization only under measured memory pressure.

- Precondition: memory_psi_some > 0 or memory_psi_full > 0 (actual pressure,
  not just high utilization).
- Applicability: background processes with reclaimable memory; not protected.
- Permissions: cgroup v2 `memory.high` write (delegated) or root.
- Method: set `memory.high` above the process's normal working set; never
  `memory.max`.
- Verification: measure refaults, swap activity, reclaim effectiveness.
- Rollback: restore original `memory.high` (or remove).

## LEVEL 4: CRITICAL PRESSURE

Stronger controls only on eligible workloads with strict safeguards.

- Precondition: sustained memory or CPU pressure.
- Applicability: eligible non-protected workloads only.
- Permissions: cgroup write.
- Method: stronger `cpu.weight` reduction; `memory.high` near working set.
- Verification: confirm no OOM kills, no service interruption.
- Rollback: full restore.

## LEVEL 5: EXPLICIT SUSPENSION

User-authorized suspension of explicitly selected processes. Never automatic.

## Protection rules (always evaluated before any optimization)

Protected workloads are never optimized:
- Audio playback
- Voice/video calls
- Notifications
- SSH sessions and terminals
- Servers and databases
- Downloads and file transfers
- Compilers and background builds
- Backup and synchronization processes
- Accessibility software
- User-defined critical applications

Protection is based on workload characteristics and explicit configuration,
not process names alone. Users may override classifications.

## Profiles

- balanced (default): visual idle only, no aggressive CPU/memory limits.
- aggressive: stronger background scheduling and memory controls (low-RAM).
- battery: battery-aware, reduce background activity.
- performance: minimal intervention.
- development: protect compilers, language servers, builds.
- custom: user-defined.
