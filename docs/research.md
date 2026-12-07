# Research

## Status
PHASE 0 research completed. Findings below are drawn from primary documentation and upstream sources.

## Sources

### Hyprland IPC
- [Hyprland Wiki — IPC](https://wiki.hypr.land/ipc) (latest git, updated Aug/Sep 2026)
- [Hyprland Wiki — IPC v0.57.0](https://wiki.hypr.land/0.57.0/ipc/)
- [Hyprland source — Commands.cpp](https://github.com/hyprwm/Hyprland/blob/main/src/ipc/s1/Commands.cpp)
- [hyprland-rs data types](https://github.com/hyprland-community/hyprland-rs/blob/master/src/data/regular.rs)
- [hyprland-socket Python library](https://github.com/BlueManCZ/hyprland-socket)
- [HyDE-Project hyde-ipc](https://github.com/HyDE-Project/hyde-ipc)

### Linux kernel resource management
- [Control Group v2 — kernel docs](https://docs.kernel.org/admin-guide/cgroup-v2.html)
- [PSI — Pressure Stall Information — kernel docs](https://docs.kernel.org/accounting/psi.html)
- [systemd Resource Pressure Handling](https://systemd.io/PRESSURE/)
- [systemd-oomd](https://www.freedesktop.org/software/systemd/man/latest/systemd-oomd.service.html)

### Wayland
- [Wayland Protocol Specification, Appendix A — wl_surface::frame](https://wayland.freedesktop.org/docs/html/apa.html)
- [Wayland book — Frame callbacks](https://wayland-book.com/surfaces-in-depth/frame-callbacks.html)
- [emersion — Writing a Wayland rendering loop](https://emersion.fr/blog/2018/wayland-rendering-loop)

## Hyprland IPC findings

Hyprland exposes two UNIX domain sockets under `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/`:
- `.socket.sock` — command socket (hyprctl-like requests). Evaluated **synchronously**; any unclosed connection freezes Hyprland until a 5-second timeout. Open immediately before writing and close afterward.
- `.socket2.sock` — event socket. Emits `EVENT>>DATA\n` lines to connected clients.

Relevant commands:
- `workspaces`, `activeworkspace` — workspace list / active workspace
- `clients` — window list (address, pid, workspace, title, class, focused, floating, fullscreen, pinned, monitor)
- `monitors`, `activewindow`, `layers`, `version` — monitor, active window, layers, version info

Relevant events:
- `workspace` / `workspacev2` — workspace change (WORKSPACENAME or WORKSPACEID,WORKSPACENAME)
- `focusedmon` / `focusedmonv2` — active monitor change (MONNAME,WORKSPACE...)
- `activewindow` / `activewindowv2` — active window changed (WINDOWCLASS,WINDOWTITLE or WINDOWADDRESS)
- `openwindow` / `closewindow` / `movewindow` — window lifecycle
- `fullscreen` — fullscreen status change (0/1)
- `pin` — window pinned/unpinned (WINDOWADDRESS,PINSTATE)
- `monitoradded` / `monitorremoved` — monitor hotplug
- `activespecial` / `activespecialv2` — special workspace changes
- `minimized` — minimize request (WINDOWADDRESS,0/1)

Key design implication: the current `rm-hyprland` backend opens a fresh command-socket connection per `send_command` call, which matches Hyprland's synchronous-evaluation warning. `event_stream` is not yet implemented; PHASE 1 polls snapshots.

## Linux cgroup v2 / PSI findings

Relevant cgroup v2 files (per cgroup, under /sys/fs/cgroup):
- `cpu.weight` (1–10000, default 100): proportional CPU share under contention. Idle CPU is still fully available to any group.
- `cpu.max`: hard CPU quota (e.g. `50000 100000` = half a CPU). Applies regardless of idle CPU.
- `memory.high`: throttle line. Breach triggers reclaim and slows allocations; nothing is killed. Preferred for background throttling.
- `memory.max`: hard limit. Reclaim fails → OOM killer inside the group.
- `memory.min` / `memory.low`: protections from reclaim.
- `memory.events`: records OOM, reclaim, throttle events.
- `cpu.pressure`, `memory.pressure`, `io.pressure`: per-cgroup PSI.
- `cgroup.procs`, `cgroup.threads`: process membership.

System-wide PSI in /proc/pressure/{cpu,memory,io}:
- Format: `some avg10=X avg60=Y avg300=Z total=N` and `full ...`
- `some` = share of time at least one task stalled; `full` = share of time all non-idle tasks stalled.

Permission notes:
- Writing cgroup limit files generally requires ownership/delegation of the cgroup subtree (systemd `Delegate=yes` for user slices) or root.
- Unprivileged users can create PSI triggers; window size must be a multiple of 2s.
- `memory.high` is the safest background memory control (no OOM kill). `memory.max` risks killing workloads and must not be applied automatically.

## Wayland / frame-callback findings

`wl_surface.frame` requests a frame callback; the compositor sends `done` when ready for a new frame. The protocol says a server should avoid signaling frame callbacks for surfaces that are not visible (off-screen or fully occluded).

Important caveat: in practice, compositor behavior varies. GTK clients may continue receiving frame callbacks while hidden, so frame-callback absence is not a reliable universal invisibility signal on its own. Compositor-level visibility (workspace/monitor/occlusion) must be combined with frame-callback observation.

Frame callbacks throttle redrawing (CPU/GPU) but do not directly reduce application RAM. They must be measured separately against CPU, GPU, and memory effects, per the project's non-negotiable rules.

## Feasibility assessment: Chromium-inspired rendering on Hyprland

**Feasible, with caveats:**

1. Window visibility is detectable from Hyprland IPC (`clients` + `monitors` + workspace state). A window on an inactive workspace and not on any monitor is genuinely backgrounded. Pinned/special/floating/fullscreen windows must be excluded.

2. Hyprland does not expose a direct "stop this client's rendering" control. There is no Hyprland IPC command to suspend a client's frame callbacks or throttle its rendering. The compositor controls frame-callback delivery; an external daemon cannot universally force every Wayland client to stop rendering.

3. Therefore the least-invasive effective mechanism is:
   - Detect invisible/background windows via Hyprland IPC.
   - Apply cgroup v2 `cpu.weight` reduction and optional `memory.high` to the window-owning process (and tree) to reduce CPU scheduling and memory pressure.
   - Investigate optional Hyprland plugin integration for compositor-level frame scheduling (not required for MVP).
   - Rely on application-specific adapters (browser background throttling, Electron, etc.) where available.

4. Frame callbacks are client-driven; an external daemon cannot read a client's frame-callback state. The daemon observes visibility, not rendering activity directly.

**Conclusion:** The Chromium-inspired concept maps to Hyprland as: detect background/invisible windows → apply reversible cgroup-based CPU and (pressure-gated) memory controls → restore on focus. Compositor-level rendering control is a future optional plugin, not an MVP dependency.

## External daemon vs optional compositor plugin

| Dimension | External daemon (MVP) | Optional compositor plugin |
|---|---|---|
| Compositor dependency | None; works with stock Hyprland | Requires Hyprland plugin build/load |
| Installation complexity | Low (systemd user service + socket) | Higher (plugin compiled against Hyprland) |
| Rendering control | Indirect (cgroup CPU/memory + adapters) | Direct (frame scheduling, damage) |
| Upgrade safety | Safe; independent of compositor version | Tied to Hyprland ABI/version |
| Multi-compositor future | Abstract backend trait | Per-compositor plugin each |
| Risk | Low | High (plugin can destabilize compositor) |

**Decision:** MVP = external daemon using Hyprland IPC + cgroup v2 + application adapters. Optional Hyprland plugin investigated post-MVP for direct frame scheduling. This matches the architecture's `CompositorBackend` trait, which keeps the daemon backend-agnostic.

## Linux resource-management mechanism comparison

| Mechanism | What it controls | Privilege | Safe for background? | Reversible? |
|---|---|---|---|---|
| cgroup v2 `cpu.weight` | CPU scheduling share | Delegated/user cgroup or root | Yes (idle CPU still available) | Yes |
| cgroup v2 `cpu.max` | Hard CPU quota | Delegated/user cgroup or root | Risky (starves even when idle) | Yes |
| cgroup v2 `memory.high` | Memory throttle/reclaim | Delegated/user cgroup or root | Yes (no kill) | Yes |
| cgroup v2 `memory.max` | Hard memory limit | Delegated/user cgroup or root | No (OOM kill risk) | Yes, but dangerous |
| PSI triggers | Pressure notification | Unprivileged (2s window min) | Yes (read-only) | N/A (signal only) |
| `process_madvise`/`madvise` | Page reclamation hints | Process owner or ptrace | Yes | Yes |
| nice/ionice | Process priority | Process owner or root | Yes | Yes |
| SIGSTOP/SIGKILL | Process freeze/terminate | Process owner or root | No (prohibited) | No |

Recommended defaults: `cpu.weight` reduction for background CPU, `memory-high` only under measured memory pressure, never `memory.max` automatically, never SIGSTOP/SIGKILL.

## Verified capabilities vs proposed

Verified (documented kernel/Hyprland behavior):
- Hyprland IPC exposes workspace, window, monitor state.
- cgroup v2 `cpu.weight`, `memory.high`, PSI are available to unprivileged user services with delegated cgroups.
- Wayland frame callbacks throttle client rendering but compositor visibility behavior varies.

Proposed / to verify in implementation:
- Window-to-process association via Hyprland `clients` (pid field) — needs confirmation of pid reliability.
- Per-process `memory.high` via delegated user cgroup — needs cgroup subtree delegation check.
- Application adapters for browser/Electron background throttling — future work.

## Research documentation convention

This file records verified capabilities, experimental capabilities, and proposed future capabilities. It will be updated as implementation confirms or refutes each assumption.
