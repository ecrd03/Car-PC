# Car PC for the 2004 Lexus IS300

After cloning, run `cp -n config.env.example config.env` before using `./setup.sh`. Adjust the wallpaper paths in `config.env` if you cloned outside `~/Projects/Car-PC`.

Open **Car PC** from the Mint menu. The 674 × 379 logical window previews a 7-inch 16:9 screen on this 2880 × 1800 MacBook at 2× scaling. Use F11 on the installed panel. Spotify is home. Sign in directly with Spotify. Maps opens Google Maps for planning, with a separate GPS map button for live OpenStreetMap position. Vehicle and range readings stay blank without data. Settings includes volume controls for the MacBook output. The optional USB phone session is described below.

Google Maps uses the embedded Chrome panel with a WebKitGTK fallback on X11. Switching screens hides it without opening a browser tab or discarding the map. Spotify opens at 75% of the desktop scale. Apps offers Netflix, HBO Max, Hulu, YouTube and the Steam store. Each site uses a dedicated Chrome profile under ~/.local/share/carpc. Select Apps to return to the launcher. Leaving a video site closes its panel. Subscription playback depends on the provider, account and browser support. Third-party pages control their own appearance and can open separate sign-in dialogs. Use F11 or Escape when the dashboard has keyboard focus. Spotify and Google Maps require internet. Spotify account playback rules still apply.

Drag to move around the map. Use **+** and **−** in the top bar on Chrome and Android. On **GPS Map**, use the side buttons, pinch, double-tap, or scroll. Dragging or zooming at a point pauses GPS following. Tap **Recenter** once a fix is available to follow the car again.

## Android Maps inside Car PC

On this Linux x86-64 system, run `./scripts/install-phone-maps.sh` once to install the pinned scrcpy package. The existing USB launcher also requires its local ADB, Xvfb, Openbox and VNC tools. Start `./scripts/phone-session.sh` with the phone authorized and use AVNC as usual.

In a new USB session, **Maps** starts Android Google Maps on a separate virtual display inside the dashboard. Search and start guidance there while parked. Android may prompt for location access again. **Web** selects the browser map, **Android** returns to the phone panel, and **GPS Map** opens the local tracking view. Switching panels keeps the Android display alive. If the display process fails, the dashboard switches to the web map. The desktop launcher keeps using web Maps.

The car touchscreen reconnects through the enabled carpc-phone-watch@ service. It checks the authorized USB serial at login and after unplugging. Unlock the phone if prompted and enter the temporary AVNC password shown on the laptop if requested. To pause automatic launch, run `systemctl --user stop "carpc-phone-watch@*.service" carpc-phone.service`.
Phone audio stays on Android. Spotify keeps the PC's selected audio output. Ending the session or restarting Car PC removes the virtual display and can interrupt navigation. Finish any active phone route before testing a new session.

## Settings

Open **Settings → Style** and tap a preview to switch layouts. Studio uses flat controls and a bottom bar. Tape has numbered stereo presets. Flow puts navigation on the left for taller maps and media. Original keeps the previous dashboard.

Each layout remembers its own color theme. Choose Slate, Mint, Iris, Graphite, Mono, Amber or Day. Embedded websites, [app icons](assets/icons/SOURCES.md) and video feeds keep their own colors.

Open **Settings → Controls** for volume and map stats. Tap a stat to add or remove it on both map views. Choose up to four of range, fuel, oil temperature, speed and coolant temperature. Deselect one before adding a fifth. You can hide all readings. The app saves changes in `$XDG_CONFIG_HOME/carpc/settings.json`, normally `~/.config/carpc/settings.json`. Unavailable readings show a dash.

**Settings → Controls → Refresh** restarts Car PC and reloads saved settings. An open entertainment site returns to Apps. Playback and camera previews can be interrupted. A completely frozen app may need to be closed from Linux.

GPS map reads local gpsd on port 2947. Install and configure gpsd for the USB receiver before using it. With a position fix and GPS map selected, nearby tile requests reveal the approximate area to OpenStreetMap. Tiles are cached in ~/.cache/carpc. No coordinates are forwarded to Google Maps by this integration.

## USB internet for the Samsung

The installed carpc-internet@ service runs [Gnirehtet 2.5.1](https://github.com/Genymobile/gnirehtet/releases/tag/v2.5.1) from ~/.local/share/carpc/gnirehtet. Android uses the VPN slot for public IPv4 traffic over USB, with Google DNS. Local networks such as Backup stay on Wi-Fi. The service starts at login and waits for the configured USB serial. If Android requests VPN permission, confirm it on the touchscreen.

To turn sharing off, stop and disable the active carpc-internet@ instance with systemctl --user disable --now followed by its unit name, then disconnect Gnirehtet on Android. If the phone is unplugged and no longer has internet, disconnect Gnirehtet in Android VPN settings.

## Dashcam

On the USB touchscreen, Dashcam opens Peztio inside Car PC. Keep the Samsung connected to Backup. Select Connect for the A4 if it shows Camera Offline. If playback fails, leave fullscreen, tap the back arrow in Peztio and reconnect. Use the expand icon for landscape video. Leaving Dashcam closes the virtual display.

On the laptop desktop, opening Dashcam looks for Backup on wlp3s0 when the NetworkManager profile carpc-backup exists. If visible, it temporarily replaces Auto Eric. Leaving Dashcam restores Auto Eric. Other active networks are left alone. Wi-Fi association alone does not provide video to the USB preview.

On the desktop, Front and Rear select a live preview through GStreamer. Leaving Dashcam closes the capture process. No footage or audio is recorded. The default V4L2 paths are /dev/video0 and /dev/video2. Set CARPC_FRONT_CAMERA and CARPC_REAR_CAMERA to your camera paths if they differ. Prefer stable paths under /dev/v4l/by-id when available. Verify the physical view of each camera before relying on the labels.

## Development

On this machine Rust lives in ~/.cargo/bin. Run from the repository root.

```bash
source "$HOME/.cargo/env"
cargo run
cargo run -- --maps
cargo run -- --settings
cargo run -- --apps
cargo run -- --dashcam
cargo test --workspace
./scripts/install-app.sh
./scripts/install-app.sh --check
```

The installer uses the release build, serializes installations and checks for source changes while building. It replaces the executable atomically under ~/.local. Use `--check` to compare the current sources, build and installation. Restart the app to load an update. It needs Linux X11 and OpenGL, with google-chrome, pactl, gst-launch-1.0 and curl for desktop actions.

| Location | Responsibility |
| --- | --- |
| app/src/main.rs | Window, navigation, asynchronous action queue |
| app/src/preferences.rs | Saved theme and map selections |
| app/src/components | Layout, colors, touch buttons and gauge renderers |
| app/src/screens | Numeric readings, GPS map, audio, camera preview and Apps |
| crates/core | Reading units and nonblocking Telemetry contract |
| crates/simulator | Test fixtures only, excluded from the app |
| crates/linux | X11 browser panels, gpsd and system audio |
| assets | Launcher artwork |

Add a screen under app/src/screens, register its Screen variant and connect it to navigation in main.rs. Add new device integrations in crates/ with their own manifests. Keep hardware reads on workers and implement Telemetry over their latest sample. The UI should never wait for the adapter.

See [the build plan](BUILD_PLAN.md) for hardware and future services.

---

## Optional GNOME desktop setup

The following legacy scripts customize a separate GNOME desktop. They are unnecessary for running the Rust app on Cinnamon.

# Car-PC Linux UI Setup (Windows 11 Feel + Auto Day/Night)

Automatically detects and configures **both Linux Mint (Cinnamon)** and **Ubuntu Desktop (GNOME 22.04 / 24.04+)**:

- **Windows 11-style centered taskbar**:
  - **Linux Mint Cinnamon**: Moves the Menu icon and pinned/open app icons to the **center** of the bottom 48px taskbar, keeping the system tray & clock on the right—just like Windows 11.
  - **Ubuntu GNOME**: Moves Ubuntu Dock to the bottom, centers the **Ubuntu icon + app icons** in the middle (`minimize-or-previews` click action, dash running indicators), and optionally merges the top bar + dock into a single Windows 11 taskbar via `--win11-panel`.
- **Windows 11 window controls & snapping**: Top-right minimize/maximize/close buttons, centered new windows, and edge snapping.
- **Fast Windows 11-style File Explorer**: Configures **Nemo** by default (built into Linux Mint; installs via `apt` on Ubuntu) with Details view (`Name | Date modified | Type | Size`), folders sorted first, Back/Forward/Up toolbar, split pane (`F3`), hidden legacy menu bar (`Alt` toggles it), and matching GTK3/GTK4 Open/Save dialogs. Also supports `--explorer dolphin` or `--explorer nautilus`.
- **Automatic Day / Night mode based on time**:
  - Switches Light/Dark desktop theme, GTK theme, and browser/app dark-mode portal (`org.x.apps.portal` / `org.gnome.desktop.interface`) automatically via a lightweight `systemd --user` timer.
  - Syncs built-in **Night Light** (warm screen tint) to the exact same `DAY_START` / `NIGHT_START` schedule—even offline without GPS/location services.

---

## Quick Start

Make sure you `cd` into the project directory first:

```bash
cd ~/Projects/Car-PC
./setup.sh
```

### Optional Modes

- **Preview changes without modifying anything**:
  ```bash
  cd ~/Projects/Car-PC && ./setup.sh --dry-run
  ```
- **Ubuntu GNOME single merged Windows 11 bottom taskbar**:
  ```bash
  cd ~/Projects/Car-PC && ./setup.sh --win11-panel
  ```
- **Use Dolphin or built-in Nautilus instead of Nemo**:
  ```bash
  cd ~/Projects/Car-PC && ./setup.sh --explorer dolphin
  ```
- **Skip `apt` installs (offline mode)**:
  ```bash
  cd ~/Projects/Car-PC && ./setup.sh --no-install
  ```

---

## Customize Settings

Edit `config.env` before running `./setup.sh` (or edit `~/.config/car-pc/config.env` directly for Day/Night times):

- `DAY_START="07:00"` / `NIGHT_START="19:00"` — 24-hour switch times
- `NIGHT_LIGHT_TEMPERATURE=2700` — Night warmth in Kelvin (lower = warmer, e.g. `2200`)
- `CINNAMON_PANEL_HEIGHT=48` / `DOCK_ICON_SIZE=48` — Taskbar / icon size
- `UBUNTU_ICON_SIDE="left"` — `"left"` (Windows 11 style) or `"right"` of centered apps
- `CINNAMON_DAY_GTK_THEME` / `CINNAMON_NIGHT_GTK_THEME` — Linux Mint day/night themes (defaults: `Mint-Y-Aqua` / `Mint-Y-Dark-Aqua`)
- `BRIGHTNESS_CONTROL=false` — Set `true` (requires `brightnessctl`) to also dim the screen at night

Apply schedule changes immediately:

```bash
~/.local/bin/carpc-daynight auto --force --sync-night-light
```

---

## Manual Testing & Status

```bash
~/.local/bin/carpc-daynight status                     # Show schedule & current desktop state
~/.local/bin/carpc-daynight night                      # Preview night mode now
~/.local/bin/carpc-daynight day                        # Preview day mode now
~/.local/bin/carpc-daynight auto --sync-night-light    # Return to automatic schedule
```

Check the background timer:

```bash
systemctl --user status carpc-daynight.timer
```

---

## Uninstall / Reset

```bash
cd ~/Projects/Car-PC && ./uninstall.sh
```

Your original settings from before the first run are backed up at `~/.config/car-pc/backup-gsettings.txt`.
