# ADR-001: External daemon via Hyprland IPC (MVP), optional compositor plugin post-MVP

**Status:** Accepted
**Date:** 2026-12-07
**Deciders:** rustedMemory engineering

## Context
rustedMemory needs to observe Hyprland workspace/window state and, eventually,
influence application rendering and resource use. Two integration approaches
were considered: (A) an external daemon using Hyprland's Unix domain socket IPC,
and (b) an optional Hyprland plugin loaded into the compositor.

## Decision
Adopt the external daemon via Hyprland IPC as the MVP integration. Investigate
an optional Hyprland plugin post-MVP for direct frame scheduling.

## Options considered

### Option A: External daemon via Hyprland IPC
| Dimension | Assessment |
|---|---|
| Complexity | Low — reuses existing socket protocol, no compositor build |
| Cost | Low — systemd user service, Unix socket |
| Scalability | High — independent of compositor process |
| Team familiarity | High — Rust + Tokio + Unix sockets |

**Pros:** Works with stock Hyprland; safe across Hyprland upgrades; backend trait
keeps daemon compositor-agnostic; low risk.
**Cons:** Indirect rendering control (cgroup CPU/memory + adapters only); cannot
directly throttle client frame callbacks.

### Option B: Optional Hyprland plugin
| Dimension | Assessment |
|---|---|
| Complexity | High — plugin compiled against Hyprland, ABI-coupled |
| Cost | High — build, package, load per Hyprland version |
| Scalability | Medium — runs inside compositor process |
| Team familiarity | Low — Hyprland C++ plugin API |

**Pros:** Direct frame scheduling and damage control.
**Cons:** Tied to Hyprland version/ABI; can destabilize the compositor; higher
installation complexity; per-compositor plugin needed for multi-backend support.

## Trade-off analysis
Option A delivers the MVP safely and quickly. Direct rendering control (Option B)
is deferred because the Chromium-inspired concept can be delivered at the
process/resource level (cgroup CPU weight, memory.high, application adapters)
without compositor-level control. Compositor-level control is valuable but not
required to validate the core principle.

## Consequences
- Easier: installation, upgrades, multi-compositor abstraction, testing without
  a running compositor.
- Harder: direct rendering/throttling control (post-MVP plugin work).
- Revisit: when a Hyprland plugin API stabilizes and there is measured evidence
  that process-level controls are insufficient for visual-idle savings.

## Action items
- [ ] Implement rm-hyprland IPC backend (snapshot polling in PHASE 1).
- [ ] Implement event_stream using socket2 events.
- [ ] Record plugin investigation as a future ADR when pursued.
