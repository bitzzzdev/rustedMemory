# Troubleshooting

## Daemon will not start
- Check the config path exists and is valid TOML (`config/default.toml`).
- Check `RUST_LOG` or configured `log_level` for startup errors.
- The daemon degrades gracefully when Hyprland is not running (offline mode).

## Hyprland backend not connected
- Confirm Hyprland is running: `echo $HYPRLAND_INSTANCE_SIGNATURE` is set.
- Confirm the socket exists: `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock`.
- The backend warns and continues offline when the socket is absent.

## CLI cannot connect to daemon
- Confirm the daemon (`rmd`) is running.
- Confirm the socket path matches (`/run/user/1000/rm/daemon.sock` by default).

## cgroup writes denied
- The daemon runs as a systemd user service. Ensure the user cgroup subtree is
  delegated (`Delegate=yes` in the user service unit) or run with appropriate
  permissions. Writes degrade gracefully when denied.

## No optimization applied (observe-only PHASE 1)
- PHASE 1 intentionally applies no optimizations. Visual-idle and CPU/memory
  engines are implemented in PHASE 2–4.
