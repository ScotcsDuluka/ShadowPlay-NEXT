# NEXT Container

NEXT Container is split between a Session 0 service and a desktop-session owner:

- `NEXT Container.exe` runs the service-side control plane under the Service Control Manager.
- `NEXT Container User.exe` owns the desktop Overlay worker chain in the interactive session. The Launcher starts it and restarts it if it exits; the service does not launch window-owning processes from Session 0.
- The current `Container.config.json` `User.Enabled` field is parsed but does not gate this Launcher-owned base chain. Do not treat it as an operational on/off switch.

## Desktop worker chain

When `OSC.Enabled` is true, Container User supervises these fixed app-root paths in dependency order:

1. `Overlay On-Screen Control\OSC\NEXT Overlay\Backend\NEXT Backend\NEXT Backend.exe` — loopback Backend on `127.0.0.1:59015`.
2. `Overlay On-Screen Control\OSC\NEXT Overlay\NEXT Helper\NEXT Helper.exe` — HTTP/IPC and static asset bridge on `127.0.0.1:59014`.
3. NEXT OSC host — `Overlay.OverlayUi == "next"` selects `NEXT OSC128.exe`; otherwise the legacy `NEXT OSC.exe` under NEXT OSC73 is selected.
4. `NEXT Container\NEXT SPHelper.exe` — desktop hotkey helper.

Backend and Helper must each answer their own `/health` identity contract before downstream workers are allowed to start. Each worker is supervised as a child owned by this Container User instance; shutdown is reverse order. Children are also assigned to the owner's kill-on-close job.

NEXT Helper can launch a local Backend when run standalone. Under Container User, the Backend is already healthy before Helper starts, so Helper attaches to it instead of creating a second Backend process.

## Data and control ownership

- NEXT Backend owns persistent Overlay Data; NEXT Helper is the UI-facing route to it.
- Container publishes its validated events to NEXT Backend on port 59015.
- Control-token file location is passed only to Backend and Helper through the fixed `NEXT_OVERLAY_CONTROL_TOKEN_FILE` environment variable.
- Runtime data and logs for Container are resolved through its per-user/service Paths layout, outside the app tree.

Cargo target names are copied to the deployed executable names by the build lane. See `MIGRATION.md` for implementation history, verification checkpoints and remaining runtime gates. Container integration source changes require the matching Build-DEV lane and runtime verification before deployment.
