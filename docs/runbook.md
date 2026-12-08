# Runbook: operating rustedMemory

## When to use this runbook

Use this runbook to start, stop, check, and troubleshoot the rustedMemory daemon in a running Hyprland/Wayland session.

## Prerequisites and access

- Linux running Hyprland on Wayland
- The `rmd` daemon binary and `rm` CLI installed (see README Installation)
- A user systemd session (for the systemd user service)
- Read access to `/run/user/$UID/hypr/$HYPRLAND_INSTANCE_SIGNATURE/` (Hyprland IPC sockets)
- Write access to the delegated cgroup subtree (for CPU/memory optimizations)

## Start the daemon

As a systemd user service:

```sh
systemctl --user enable --now rustedMemory@.service
```

Or manually:

```sh
rmd --config config/default.toml
```

The daemon degrades gracefully when Hyprland is not running (offline mode).

## Check status

Query the daemon over its Unix domain socket:

```sh
rm status
```

This returns JSON with the backend connection status, observed windows, and observed processes.

## Stop the daemon

```sh
systemctl --user stop rustedMemory@.service
```

## Restart the daemon

```sh
systemctl --user restart rustedMemory@.service
```

## Rollback an optimization

Every applied optimization captures original state (`OriginalState`) and is reversible. On daemon shutdown or crash, the state machine reconciles against the live system and rolls back stale optimizations on restart.

To roll back manually, restart the daemon; it reconciles window/process state against live Hyprland IPC and restores original cgroup weight and memory.high values where they were applied.

## Troubleshooting

### Daemon will not start

- Check the config path exists and is valid TOML (`config/default.toml`).
- Check `RUST_LOG` or the configured `log_level` for startup errors.
- The daemon degrades gracefully when Hyprland is not running (offline mode).

### Hyprland backend not connected

- Confirm Hyprland is running: `echo $HYPRLAND_INSTANCE_SIGNATURE` is set.
- Confirm the socket exists: `$XDG_RUNTIME_DIR/hypr/$HYPRLAND_INSTANCE_SIGNATURE/.socket.sock`.
- The backend warns and continues offline when the socket is absent.

### CLI cannot connect to daemon

- Confirm the daemon (`rmd`) is running.
- Confirm the socket path matches (`/run/user/1000/rm/daemon.sock` by default).

### cgroup writes denied

- The daemon runs as a systemd user service. Ensure the user cgroup subtree is delegated (`Delegate=yes` in the user service unit) or run with appropriate permissions. Writes degrade gracefully when denied.

## Escalation

Open an issue on GitHub at https://github.com/bitzzzdev/rustedMemory/issues with the daemon log output, the config file, and the steps to reproduce.
