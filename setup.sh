#!/usr/bin/env bash
# Car-PC Linux Desktop UI Setup Script (Linux Mint Cinnamon & Ubuntu GNOME)
# Configures your desktop with:
#   - Windows 11-style centered bottom taskbar with Menu/Ubuntu icon & apps in the middle
#   - Windows 11 window controls, snapping, and fast File Explorer (Nemo / Dolphin / Nautilus)
#   - Automatic Day/Night light/dark theme switching + Night Light based on time of day
#
# Usage:
#   ./setup.sh [--dry-run] [--no-install] [--win11-panel] [--explorer nemo|dolphin|nautilus] [--config PATH]

set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CONFIG_FILE="$REPO_DIR/config.env"
DRY_RUN=false
NO_INSTALL=false
CLI_WIN11_PANEL=""
CLI_EXPLORER=""

USER_CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/car-pc"
USER_BIN_DIR="$HOME/.local/bin"
USER_SYSTEMD_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"

usage() {
  cat <<'EOF'
Usage: ./setup.sh [OPTIONS]

Options:
  --dry-run                    Print actions without modifying the system
  --no-install                 Skip apt package installation (use already-installed apps only)
  --win11-panel                Ubuntu GNOME: enable single bottom taskbar (installs Dash to Panel)
  --explorer NAME              Choose file explorer: nemo (default), dolphin, or nautilus
  --config PATH                Path to custom config.env
  -h, --help                   Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --dry-run)
      DRY_RUN=true
      shift
      ;;
    --no-install)
      NO_INSTALL=true
      shift
      ;;
    --win11-panel)
      CLI_WIN11_PANEL="true"
      shift
      ;;
    --explorer)
      if [[ $# -lt 2 ]]; then
        echo "Error: --explorer requires nemo, dolphin, or nautilus" >&2
        exit 1
      fi
      CLI_EXPLORER="$2"
      shift 2
      ;;
    --config)
      if [[ $# -lt 2 ]]; then
        echo "Error: --config requires a file path" >&2
        exit 1
      fi
      CONFIG_FILE="$2"
      shift 2
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Error: Unknown option: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

if [[ ! -f "$CONFIG_FILE" ]]; then
  echo "Error: Config file not found: $CONFIG_FILE" >&2
  exit 1
fi

# shellcheck disable=SC1090
source "$CONFIG_FILE"

if [[ -n "$CLI_WIN11_PANEL" ]]; then
  WIN11_SINGLE_TASKBAR="$CLI_WIN11_PANEL"
fi
if [[ -n "$CLI_EXPLORER" ]]; then
  FILE_EXPLORER="$CLI_EXPLORER"
fi

case "${FILE_EXPLORER:-nemo}" in
  nemo|dolphin|nautilus) ;;
  *)
    echo "Error: Invalid FILE_EXPLORER '${FILE_EXPLORER}'. Must be nemo, dolphin, or nautilus." >&2
    exit 1
    ;;
esac

log() {
  printf '[car-pc] %s\n' "$*"
}

warn() {
  printf '[car-pc] WARNING: %s\n' "$*" >&2
}

run_cmd() {
  if [[ "$DRY_RUN" == "true" ]]; then
    printf '[dry-run]'
    printf ' %q' "$@"
    printf '\n'
  else
    "$@"
  fi
}

schema_exists() {
  local schema="$1"
  gsettings list-schemas 2>/dev/null | grep -Fx "$schema" >/dev/null
}

detect_desktop() {
  if [[ "${XDG_CURRENT_DESKTOP:-}" == *"Cinnamon"* ]]; then
    echo "cinnamon"
  elif [[ "${XDG_CURRENT_DESKTOP:-}" == *"GNOME"* || "${XDG_CURRENT_DESKTOP:-}" == *"ubuntu"* ]]; then
    echo "gnome"
  elif schema_exists org.cinnamon && ! schema_exists org.gnome.shell; then
    echo "cinnamon"
  else
    echo "gnome"
  fi
}

# Resolve optional schemadir for GNOME Shell extensions (Ubuntu Dock, Dash to Panel, Tiling Assistant)
find_schemadir() {
  local schema="$1"
  shift
  if schema_exists "$schema"; then
    echo ""
    return 0
  fi
  local dir
  for dir in "$@"; do
    if [[ -d "$dir" ]] && gsettings --schemadir "$dir" list-schemas 2>/dev/null | grep -Fx "$schema" >/dev/null; then
      echo "$dir"
      return 0
    fi
  done
  return 1
}

gset_checked() {
  local schemadir="$1"
  local schema="$2"
  local key="$3"
  local value="$4"

  if [[ "$DRY_RUN" == "true" ]]; then
    if [[ -n "$schemadir" ]]; then
      echo "[dry-run] gsettings --schemadir $schemadir set $schema $key $value"
    else
      echo "[dry-run] gsettings set $schema $key $value"
    fi
    return 0
  fi

  local keys
  if [[ -n "$schemadir" ]]; then
    keys="$(gsettings --schemadir "$schemadir" list-keys "$schema" 2>/dev/null || true)"
  else
    keys="$(gsettings list-keys "$schema" 2>/dev/null || true)"
  fi

  if ! printf '%s\n' "$keys" | grep -Fx "$key" >/dev/null; then
    return 0
  fi

  if [[ -n "$schemadir" ]]; then
    gsettings --schemadir "$schemadir" set "$schema" "$key" "$value"
  else
    gsettings set "$schema" "$key" "$value"
  fi
}

gset_enum_if_supported() {
  local schemadir="$1"
  local schema="$2"
  local key="$3"
  local raw_val="$4"

  if [[ "$DRY_RUN" == "true" ]]; then
    gset_checked "$schemadir" "$schema" "$key" "'$raw_val'"
    return 0
  fi

  local range
  if [[ -n "$schemadir" ]]; then
    range="$(gsettings --schemadir "$schemadir" range "$schema" "$key" 2>/dev/null || true)"
  else
    range="$(gsettings range "$schema" "$key" 2>/dev/null || true)"
  fi

  if printf '%s\n' "$range" | grep -Fx "'$raw_val'" >/dev/null; then
    gset_checked "$schemadir" "$schema" "$key" "'$raw_val'"
  fi
}

install_apt_packages() {
  local packages=("$@")
  if [[ ${#packages[@]} -eq 0 ]]; then
    return 0
  fi

  if [[ "$NO_INSTALL" == "true" || "${AUTO_INSTALL_PACKAGES:-true}" != "true" ]]; then
    log "Skipping apt installation for: ${packages[*]}"
    return 0
  fi

  if ! command -v apt-get >/dev/null 2>&1; then
    warn "apt-get not found; please install manually: ${packages[*]}"
    return 0
  fi

  local missing=()
  local pkg
  for pkg in "${packages[@]}"; do
    if ! dpkg -s "$pkg" >/dev/null 2>&1; then
      missing+=("$pkg")
    fi
  done

  if [[ ${#missing[@]} -eq 0 ]]; then
    return 0
  fi

  log "Installing packages via apt: ${missing[*]}"
  run_cmd sudo apt-get update
  run_cmd sudo apt-get install -y "${missing[@]}"
}

backup_current_settings() {
  local backup_file="$USER_CONFIG_DIR/backup-gsettings.txt"
  if [[ -f "$backup_file" ]]; then
    return 0
  fi
  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[dry-run] Save initial gsettings backup to $backup_file"
    return 0
  fi

  mkdir -p "$USER_CONFIG_DIR"
  {
    echo "# Backup taken on $(date -Is)"
    for schema in \
      org.cinnamon \
      org.cinnamon.theme \
      org.cinnamon.desktop.interface \
      org.cinnamon.desktop.wm.preferences \
      org.cinnamon.desktop.peripherals.touchpad \
      org.cinnamon.gestures \
      org.cinnamon.muffin \
      org.cinnamon.settings-daemon.plugins.color \
      org.x.apps.portal \
      org.gnome.shell \
      org.gnome.shell.extensions.dash-to-dock \
      org.gnome.desktop.interface \
      org.gnome.desktop.wm.preferences \
      org.gnome.mutter \
      org.gnome.settings-daemon.plugins.color \
      org.gnome.nautilus.preferences \
      org.gnome.nautilus.list-view \
      org.nemo.preferences \
      org.nemo.window-state \
      org.nemo.list-view \
      org.nemo.desktop; do
      if schema_exists "$schema"; then
        gsettings list-recursively "$schema" 2>/dev/null || true
      fi
    done
  } > "$backup_file"
  log "Saved original settings backup to $backup_file"
}

configure_cinnamon_taskbar() {
  log "Configuring Linux Mint Cinnamon taskbar (Windows 11 centered menu + apps)..."

  if ! command -v python3 >/dev/null 2>&1; then
    warn "python3 not found; cannot update Cinnamon enabled-applets automatically."
    return 0
  fi

  local current updated
  current="$(gsettings get org.cinnamon enabled-applets 2>/dev/null || echo "[]")"
  updated="$(python3 - "$current" "${DOCK_CENTERED:-true}" "${UBUNTU_ICON_SIDE:-left}" "${DECLUTTER_TRAY:-true}" <<'PY'
import ast, sys

raw = sys.argv[1].strip()
if raw.startswith("@as "):
    raw = raw[4:].strip()
centered = sys.argv[2].lower() == "true"
icon_side = sys.argv[3].lower()
declutter = sys.argv[4].lower() == "true"

try:
    items = list(ast.literal_eval(raw))
except Exception:
    items = []

target_zone = "center" if centered else "left"
declutter_names = {"favorites@cinnamon.org", "printers@cinnamon.org"} if declutter else set()

other = []
moved_menu = []
moved_apps = []

for entry in items:
    parts = entry.split(":")
    if len(parts) < 4 or parts[0] != "panel1":
        other.append(entry)
        continue
    panel, zone, pos, name = parts[0], parts[1], parts[2], parts[3]
    rest = parts[4:]
    if name in declutter_names:
        continue
    if name in ("menu@cinnamon.org", "cinnamenu@json"):
        moved_menu.append((name, rest))
    elif name in ("grouped-window-list@cinnamon.org", "window-list@cinnamon.org", "panel-launchers@cinnamon.org"):
        moved_apps.append((name, rest))
    elif name == "separator@cinnamon.org" and zone in ("left", "center") and centered:
        continue
    else:
        other.append(entry)

if icon_side == "right":
    center_seq = moved_apps + moved_menu
else:
    center_seq = moved_menu + moved_apps

zones = {"left": [], "center": [], "right": []}
non_panel1 = []
for entry in other:
    parts = entry.split(":")
    if len(parts) >= 4 and parts[0] == "panel1" and parts[1] in zones:
        zones[parts[1]].append((parts[3], parts[4:]))
    else:
        non_panel1.append(entry)

zones[target_zone] = center_seq + zones[target_zone]

result = []
for z in ("left", "center", "right"):
    for idx, (name, rest) in enumerate(zones[z]):
        suffix = (":" + ":".join(rest)) if rest else ""
        result.append(f"panel1:{z}:{idx}:{name}{suffix}")
result.extend(non_panel1)

print("[" + ", ".join(f"'{r}'" for r in result) + "]")
PY
)"

  gset_checked "" org.cinnamon enabled-applets "$updated"

  local panel_height="${CINNAMON_PANEL_HEIGHT:-44}"
  local icon_size="${CINNAMON_ICON_SIZE:-24}"
  local sym_size="${CINNAMON_SYMBOLIC_ICON_SIZE:-20}"
  gset_checked "" org.cinnamon panels-height "['1:${panel_height}']"
  gset_checked "" org.cinnamon panel-zone-icon-sizes "'[{\"panelId\": 1, \"left\": ${icon_size}, \"center\": ${icon_size}, \"right\": 20}]'"
  gset_checked "" org.cinnamon panel-zone-symbolic-icon-sizes "'[{\"panelId\": 1, \"left\": ${sym_size}, \"center\": ${sym_size}, \"right\": 16}]'"

  if [[ "${DOCK_ALWAYS_VISIBLE:-true}" == "true" ]]; then
    gset_checked "" org.cinnamon panels-autohide "['1:false']"
  else
    gset_checked "" org.cinnamon panels-autohide "['1:true']"
  fi

  # Polish Cinnamon Menu applet (matched icon size, sharp Ubuntu logo, smooth animation)
  # and Calendar applet (Windows 11 2-line stacked clock)
  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[dry-run] Update Cinnamon menu@cinnamon.org (icon=${CINNAMON_MENU_ICON:-ubuntu-logo-icon}, size=${icon_size}, animation=true) and calendar@cinnamon.org (2-line Win11 clock)"
  else
    python3 - "${CINNAMON_MENU_ICON:-ubuntu-logo-icon}" "$icon_size" "${WIN11_STACKED_CLOCK:-true}" "${ENABLE_ANIMATIONS:-true}" <<'PY'
import glob, json, os, sys

menu_icon = sys.argv[1]
icon_size = int(sys.argv[2])
stacked_clock = sys.argv[3].lower() == "true"
enable_anim = sys.argv[4].lower() == "true"

for f in glob.glob(os.path.expanduser("~/.config/cinnamon/spices/menu@cinnamon.org/*.json")):
    with open(f, "r", encoding="utf-8") as fh:
        data = json.load(fh)
    if isinstance(data.get("menu-custom"), dict):
        data["menu-custom"]["value"] = True
    if menu_icon and isinstance(data.get("menu-icon"), dict):
        data["menu-icon"]["value"] = menu_icon
    if isinstance(data.get("menu-icon-size"), dict):
        data["menu-icon-size"]["value"] = icon_size
    if isinstance(data.get("menu-label"), dict):
        data["menu-label"]["value"] = ""
    if isinstance(data.get("enable-animation"), dict):
        data["enable-animation"]["value"] = enable_anim
    with open(f, "w", encoding="utf-8") as fh:
        json.dump(data, fh, indent=4)

if stacked_clock:
    for f in glob.glob(os.path.expanduser("~/.config/cinnamon/spices/calendar@cinnamon.org/*.json")):
        with open(f, "r", encoding="utf-8") as fh:
            data = json.load(fh)
        if isinstance(data.get("use-custom-format"), dict):
            data["use-custom-format"]["value"] = True
        if isinstance(data.get("custom-format"), dict):
            data["custom-format"]["value"] = "%-I:%M %p%n%-m/%-d/%Y"
        if isinstance(data.get("custom-tooltip-format"), dict):
            data["custom-tooltip-format"]["value"] = "%A, %B %-d, %Y"
        with open(f, "w", encoding="utf-8") as fh:
            json.dump(data, fh, indent=4)
PY
  fi
}

configure_gnome_dock() {
  log "Configuring Ubuntu GNOME centered bottom taskbar with Ubuntu icon and apps in the middle..."

  local dock_schema="org.gnome.shell.extensions.dash-to-dock"
  local dock_schemadir=""
  if dock_schemadir="$(find_schemadir "$dock_schema" \
    /usr/share/gnome-shell/extensions/ubuntu-dock@ubuntu.com/schemas \
    "$HOME/.local/share/gnome-shell/extensions/dash-to-dock@micxgx.gmail.com/schemas")"; then
    local extend_val="true"
    if [[ "${DOCK_CENTERED:-true}" == "true" ]]; then
      extend_val="false"
    fi

    local apps_at_top="true"
    if [[ "${UBUNTU_ICON_SIDE:-left}" == "right" ]]; then
      apps_at_top="false"
    fi

    local autohide_val="false"
    local fixed_val="true"
    if [[ "${DOCK_ALWAYS_VISIBLE:-true}" != "true" ]]; then
      autohide_val="true"
      fixed_val="false"
    fi

    gset_checked "$dock_schemadir" "$dock_schema" dock-position "'${DOCK_POSITION:-BOTTOM}'"
    gset_checked "$dock_schemadir" "$dock_schema" extend-height "$extend_val"
    gset_checked "$dock_schemadir" "$dock_schema" show-show-apps-button "${SHOW_UBUNTU_ICON:-true}"
    gset_checked "$dock_schemadir" "$dock_schema" show-apps-at-top "$apps_at_top"
    gset_checked "$dock_schemadir" "$dock_schema" dash-max-icon-size "${DOCK_ICON_SIZE:-48}"
    gset_checked "$dock_schemadir" "$dock_schema" icon-size-fixed true
    gset_checked "$dock_schemadir" "$dock_schema" dock-fixed "$fixed_val"
    gset_checked "$dock_schemadir" "$dock_schema" autohide "$autohide_val"
    gset_checked "$dock_schemadir" "$dock_schema" show-trash "${DOCK_SHOW_TRASH:-false}"
    gset_checked "$dock_schemadir" "$dock_schema" show-mounts "${DOCK_SHOW_MOUNTS:-false}"
    gset_checked "$dock_schemadir" "$dock_schema" custom-theme-shrink true
    gset_enum_if_supported "$dock_schemadir" "$dock_schema" click-action "minimize-or-previews"
    gset_enum_if_supported "$dock_schemadir" "$dock_schema" running-indicator-style "DASHES"
    gset_enum_if_supported "$dock_schemadir" "$dock_schema" transparency-mode "FIXED"
    gset_checked "$dock_schemadir" "$dock_schema" background-opacity "${DOCK_OPACITY:-0.85}"
  else
    if [[ "$DRY_RUN" == "true" ]]; then
      echo "[dry-run] (Note: Ubuntu Dock schema not present on this host; would configure $dock_schema on Ubuntu GNOME)"
    else
      warn "Ubuntu Dock / Dash-to-Dock schema not found."
    fi
  fi

  if [[ "${WIN11_SINGLE_TASKBAR:-false}" == "true" ]]; then
    configure_win11_single_taskbar
  fi
}

configure_win11_single_taskbar() {
  log "Configuring single Windows 11 bottom taskbar (Dash to Panel)..."
  install_apt_packages gnome-shell-extension-dash-to-panel

  local dtp_schema="org.gnome.shell.extensions.dash-to-panel"
  local dtp_schemadir=""
  if dtp_schemadir="$(find_schemadir "$dtp_schema" \
    /usr/share/gnome-shell/extensions/dash-to-panel@jderose9.github.com/schemas \
    "$HOME/.local/share/gnome-shell/extensions/dash-to-panel@jderose9.github.com/schemas")"; then
    local panel_positions='{"0":[{"element":"leftBox","visible":true,"position":"stackedTL"},{"element":"showAppsButton","visible":true,"position":"centerMonitor"},{"element":"taskbar","visible":true,"position":"centerMonitor"},{"element":"centerBox","visible":false,"position":"stackedBR"},{"element":"rightBox","visible":true,"position":"stackedBR"},{"element":"systemMenu","visible":true,"position":"stackedBR"},{"element":"dateMenu","visible":true,"position":"stackedBR"},{"element":"desktopButton","visible":true,"position":"stackedBR"}]}'
    local panel_sizes="{\"0\":$(( ${DOCK_ICON_SIZE:-48} + 8 ))}"

    gset_checked "$dtp_schemadir" "$dtp_schema" panel-positions "'{\"0\":\"BOTTOM\"}'"
    gset_checked "$dtp_schemadir" "$dtp_schema" panel-element-positions "'$panel_positions'"
    gset_checked "$dtp_schemadir" "$dtp_schema" panel-sizes "'$panel_sizes'"
    gset_checked "$dtp_schemadir" "$dtp_schema" appicon-margin 4
    gset_checked "$dtp_schemadir" "$dtp_schema" appicon-padding 4
    gset_checked "$dtp_schemadir" "$dtp_schema" show-show-apps-button "${SHOW_UBUNTU_ICON:-true}"
    gset_checked "$dtp_schemadir" "$dtp_schema" show-activities-button false
    gset_checked "$dtp_schemadir" "$dtp_schema" trans-use-custom-opacity true
    gset_checked "$dtp_schemadir" "$dtp_schema" trans-panel-opacity "${DOCK_OPACITY:-0.85}"
    gset_checked "$dtp_schemadir" "$dtp_schema" show-window-previews true
    gset_checked "$dtp_schemadir" "$dtp_schema" click-action "'CYCLE-MIN'"
  else
    if [[ "$DRY_RUN" == "true" ]]; then
      echo "[dry-run] Would configure $dtp_schema for centered Windows 11 single bottom taskbar"
    else
      warn "Dash to Panel schema not found yet. Log out and back in after installing, then re-run ./setup.sh --win11-panel"
    fi
  fi

  if command -v gnome-extensions >/dev/null 2>&1; then
    run_cmd gnome-extensions disable ubuntu-dock@ubuntu.com || true
    run_cmd gnome-extensions enable dash-to-panel@jderose9.github.com || true
    log "Note: If Dash to Panel was just installed, log out and log back in once to activate it."
  fi
}

configure_win11_windows() {
  local desktop="$1"
  if [[ "${WIN11_WINDOW_CONTROLS:-true}" != "true" ]]; then
    return 0
  fi

  log "Configuring Windows 11 window controls, snapping, and desktop feel..."
  if [[ "$desktop" == "cinnamon" ]]; then
    gset_checked "" org.cinnamon.desktop.wm.preferences button-layout "':minimize,maximize,close'"
    gset_checked "" org.cinnamon.muffin center-new-windows true
    gset_checked "" org.cinnamon.muffin edge-tiling true
    gset_checked "" org.cinnamon.muffin tile-maximize true
    if [[ "${ENABLE_ANIMATIONS:-true}" == "true" ]]; then
      gset_checked "" org.cinnamon.desktop.interface enable-animations true
      gset_checked "" org.cinnamon desktop-effects true
      gset_checked "" org.cinnamon desktop-effects-workspace true
      gset_checked "" org.cinnamon window-effect-speed 1
    fi
    if [[ -n "${CURSOR_THEME:-}" ]] && { [[ "$DRY_RUN" == "true" ]] || [[ -d "/usr/share/icons/${CURSOR_THEME}" || -d "$HOME/.icons/${CURSOR_THEME}" ]]; }; then
      gset_checked "" org.cinnamon.desktop.interface cursor-theme "'${CURSOR_THEME}'"
      gset_checked "" org.cinnamon.desktop.interface cursor-size "${CURSOR_SIZE:-24}"
    fi
  else
    gset_checked "" org.gnome.desktop.wm.preferences button-layout "':minimize,maximize,close'"
    gset_checked "" org.gnome.mutter center-new-windows true
    gset_checked "" org.gnome.mutter edge-tiling true
    if [[ "${ENABLE_ANIMATIONS:-true}" == "true" ]]; then
      gset_checked "" org.gnome.desktop.interface enable-animations true
    fi
    if [[ -n "${CURSOR_THEME:-}" ]] && { [[ "$DRY_RUN" == "true" ]] || [[ -d "/usr/share/icons/${CURSOR_THEME}" || -d "$HOME/.icons/${CURSOR_THEME}" ]]; }; then
      gset_checked "" org.gnome.desktop.interface cursor-theme "'${CURSOR_THEME}'"
      gset_checked "" org.gnome.desktop.interface cursor-size "${CURSOR_SIZE:-24}"
    fi

    if [[ "${DISABLE_HOT_CORNERS:-true}" == "true" ]]; then
      gset_checked "" org.gnome.desktop.interface enable-hot-corners false
    fi

    if [[ -n "${CLOCK_FORMAT:-}" ]]; then
      gset_enum_if_supported "" org.gnome.desktop.interface clock-format "$CLOCK_FORMAT"
    fi

    local tile_schema="org.gnome.shell.extensions.tiling-assistant"
    local tile_schemadir=""
    if tile_schemadir="$(find_schemadir "$tile_schema" \
      /usr/share/gnome-shell/extensions/tiling-assistant@ubuntu.com/schemas)"; then
      gset_checked "$tile_schemadir" "$tile_schema" enable-tiling-popup true
    fi
  fi
}

configure_win11_gestures() {
  local desktop="$1"
  if [[ "${WIN11_GESTURES:-true}" != "true" ]]; then
    return 0
  fi

  log "Configuring Windows 11-style touchpad and multi-finger gestures..."
  local nat_scroll="${TOUCHPAD_NATURAL_SCROLL:-true}"

  if [[ "$desktop" == "cinnamon" ]]; then
    # Precision touchpad basics (1-finger tap = click, 2-finger tap = right-click, 2-finger scroll)
    gset_checked "" org.cinnamon.desktop.peripherals.touchpad tap-to-click true
    gset_checked "" org.cinnamon.desktop.peripherals.touchpad two-finger-scrolling-enabled true
    gset_checked "" org.cinnamon.desktop.peripherals.touchpad natural-scroll "$nat_scroll"
    gset_checked "" org.cinnamon.desktop.peripherals.touchpad tap-and-drag true
    gset_checked "" org.cinnamon.desktop.peripherals.touchpad disable-while-typing true

    # Cinnamon built-in gestures (powered by touchegg) mapped to Windows 11 Precision Touchpad
    gset_checked "" org.cinnamon.gestures enabled true
    gset_checked "" org.cinnamon.gestures swipe-percent-threshold "uint32 35"
    gset_checked "" org.cinnamon.gestures pinch-percent-threshold "uint32 35"

    # Keep 2-finger swipes unbound so 2-finger scrolling stays pure
    gset_checked "" org.cinnamon.gestures swipe-up-2 "''"
    gset_checked "" org.cinnamon.gestures swipe-down-2 "''"
    gset_checked "" org.cinnamon.gestures swipe-left-2 "''"
    gset_checked "" org.cinnamon.gestures swipe-right-2 "''"

    # 3-finger gestures: Swipe Up = Task View (Scale), Swipe Down = Show Desktop, Left/Right = Workspaces
    gset_checked "" org.cinnamon.gestures swipe-up-3 "'TOGGLE_OVERVIEW::end'"
    gset_checked "" org.cinnamon.gestures swipe-down-3 "'TOGGLE_DESKTOP::end'"
    gset_checked "" org.cinnamon.gestures swipe-left-3 "'WORKSPACE_NEXT::end'"
    gset_checked "" org.cinnamon.gestures swipe-right-3 "'WORKSPACE_PREVIOUS::end'"
    gset_checked "" org.cinnamon.gestures tap-3 "''"

    # 4-finger gestures: Swipe Up = Virtual Desktops (Expo), Swipe Down = Show Desktop, Left/Right = Switch Desktops
    gset_checked "" org.cinnamon.gestures swipe-up-4 "'TOGGLE_EXPO::end'"
    gset_checked "" org.cinnamon.gestures swipe-down-4 "'TOGGLE_DESKTOP::end'"
    gset_checked "" org.cinnamon.gestures swipe-left-4 "'WORKSPACE_NEXT::end'"
    gset_checked "" org.cinnamon.gestures swipe-right-4 "'WORKSPACE_PREVIOUS::end'"
    gset_checked "" org.cinnamon.gestures tap-4 "''"
  else
    gset_checked "" org.gnome.desktop.peripherals.touchpad tap-to-click true
    gset_checked "" org.gnome.desktop.peripherals.touchpad two-finger-scrolling-enabled true
    gset_checked "" org.gnome.desktop.peripherals.touchpad natural-scroll "$nat_scroll"
    gset_checked "" org.gnome.desktop.peripherals.touchpad disable-while-typing true
  fi
}

pin_file_explorer_to_dock() {
  local desktop_id="$1"
  if [[ "${PIN_FILE_EXPLORER_TO_DOCK:-true}" != "true" ]]; then
    return 0
  fi
  if ! schema_exists org.gnome.shell; then
    return 0
  fi

  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[dry-run] Pin '$desktop_id' to org.gnome.shell favorite-apps"
    return 0
  fi

  if ! command -v python3 >/dev/null 2>&1; then
    warn "python3 not found; skipping taskbar favorite-apps update for $desktop_id"
    return 0
  fi

  local current updated
  current="$(gsettings get org.gnome.shell favorite-apps 2>/dev/null || echo "[]")"
  updated="$(python3 - "$current" "$desktop_id" <<'PY'
import ast, sys
raw = sys.argv[1].strip()
if raw.startswith("@as "):
    raw = raw[4:].strip()
target = sys.argv[2]
try:
    apps = list(ast.literal_eval(raw))
except Exception:
    apps = []

file_managers = {"org.gnome.Nautilus.desktop", "nemo.desktop", "org.kde.dolphin.desktop"}
out = []
replaced = False
for app in apps:
    if app in file_managers:
        if not replaced:
            out.append(target)
            replaced = True
    elif app not in out:
        out.append(app)

if not replaced:
    out.insert(0, target)

print("[" + ", ".join(f"'{a}'" for a in out) + "]")
PY
)"
  gsettings set org.gnome.shell favorite-apps "$updated"
}

configure_file_explorer() {
  local desktop="$1"
  local viewer="${FILE_EXPLORER_VIEW:-list-view}"
  log "Configuring Windows 11 File Explorer experience (selected: ${FILE_EXPLORER})..."

  # Always configure GTK3 & GTK4 FileChooser dialogs + Nautilus so Open/Save dialogs match Windows 11
  gset_checked "" org.gtk.Settings.FileChooser sort-directories-first true
  gset_checked "" org.gtk.Settings.FileChooser show-size-column true
  gset_checked "" org.gtk.Settings.FileChooser show-type-column true
  gset_checked "" org.gtk.gtk4.Settings.FileChooser sort-directories-first true
  gset_checked "" org.gtk.gtk4.Settings.FileChooser show-size-column true
  gset_checked "" org.gtk.gtk4.Settings.FileChooser show-type-column true

  if schema_exists org.gnome.nautilus.preferences; then
    gset_enum_if_supported "" org.gnome.nautilus.preferences default-folder-viewer "$viewer"
    gset_enum_if_supported "" org.gnome.nautilus.preferences click-policy "double"
    gset_checked "" org.gnome.nautilus.preferences show-delete-permanently true
    gset_enum_if_supported "" org.gnome.nautilus.preferences show-image-thumbnails "local-only"
    gset_enum_if_supported "" org.gnome.nautilus.preferences show-directory-item-counts "local-only"
    gset_checked "" org.gnome.nautilus.list-view default-visible-columns "['name', 'date_modified', 'type', 'size']"
    gset_enum_if_supported "" org.gnome.nautilus.list-view default-zoom-level "medium"
  fi

  case "${FILE_EXPLORER:-nemo}" in
    nemo)
      install_apt_packages nemo nemo-fileroller
      if schema_exists org.nemo.preferences || [[ "$DRY_RUN" == "true" ]]; then
        gset_enum_if_supported "" org.nemo.preferences default-folder-viewer "$viewer"
        gset_checked "" org.nemo.preferences sort-directories-first true
        gset_enum_if_supported "" org.nemo.preferences click-policy "double"
        gset_checked "" org.nemo.preferences show-previous-icon-toolbar true
        gset_checked "" org.nemo.preferences show-next-icon-toolbar true
        gset_checked "" org.nemo.preferences show-up-icon-toolbar true
        gset_checked "" org.nemo.preferences show-reload-icon-toolbar true
        gset_checked "" org.nemo.preferences show-new-folder-icon-toolbar true
        gset_checked "" org.nemo.preferences show-toggle-extra-pane-toolbar true
        gset_checked "" org.nemo.preferences show-search-icon-toolbar true
        gset_checked "" org.nemo.preferences show-location-entry false
        gset_checked "" org.nemo.preferences enable-delete true
        gset_enum_if_supported "" org.nemo.preferences show-image-thumbnails "local-only"
        gset_enum_if_supported "" org.nemo.preferences show-directory-item-counts "local-only"

        # Windows 11 File Explorer look: hide legacy menu bar (Alt reveals it), show toolbar, sidebar & status bar
        gset_checked "" org.nemo.window-state start-with-menu-bar false
        gset_checked "" org.nemo.window-state start-with-toolbar true
        gset_checked "" org.nemo.window-state start-with-sidebar true
        gset_checked "" org.nemo.window-state start-with-status-bar true
        gset_checked "" org.nemo.window-state side-pane-view "'places'"

        # Exact Windows 11 File Explorer column order & compact row density
        gset_checked "" org.nemo.list-view default-visible-columns "['name', 'date_modified', 'type', 'size']"
        gset_enum_if_supported "" org.nemo.list-view default-zoom-level "${NEMO_LIST_ZOOM:-small}"

        # Only disable Nemo desktop icons on GNOME so it doesn't fight GNOME Shell
        if [[ "$desktop" == "gnome" ]]; then
          gset_checked "" org.nemo.desktop show-desktop-icons false
        fi
      else
        warn "Nemo schemas not found (is nemo installed?). Run without --no-install to install nemo."
      fi

      if command -v xdg-mime >/dev/null 2>&1; then
        run_cmd xdg-mime default nemo.desktop inode/directory application/x-gnome-saved-search
      fi
      if [[ "$desktop" == "gnome" ]]; then
        pin_file_explorer_to_dock "nemo.desktop"
      fi
      ;;

    dolphin)
      install_apt_packages dolphin
      if command -v xdg-mime >/dev/null 2>&1; then
        run_cmd xdg-mime default org.kde.dolphin.desktop inode/directory
      fi
      if [[ "$desktop" == "gnome" ]]; then
        pin_file_explorer_to_dock "org.kde.dolphin.desktop"
      fi
      ;;

    nautilus)
      if command -v xdg-mime >/dev/null 2>&1; then
        run_cmd xdg-mime default org.gnome.Nautilus.desktop inode/directory
      fi
      if [[ "$desktop" == "gnome" ]]; then
        pin_file_explorer_to_dock "org.gnome.Nautilus.desktop"
      fi
      ;;
  esac
}

install_daynight_automation() {
  log "Installing automatic Day/Night switcher and systemd user timer..."
  run_cmd mkdir -p "$USER_CONFIG_DIR" "$USER_BIN_DIR" "$USER_SYSTEMD_DIR"
  run_cmd install -m 0644 "$CONFIG_FILE" "$USER_CONFIG_DIR/config.env"
  run_cmd install -m 0755 "$REPO_DIR/scripts/carpc-daynight.sh" "$USER_BIN_DIR/carpc-daynight"
  run_cmd install -m 0644 "$REPO_DIR/systemd/carpc-daynight.service" "$USER_SYSTEMD_DIR/carpc-daynight.service"
  run_cmd install -m 0644 "$REPO_DIR/systemd/carpc-daynight.timer" "$USER_SYSTEMD_DIR/carpc-daynight.timer"

  if command -v systemctl >/dev/null 2>&1; then
    if [[ "$DRY_RUN" == "true" ]]; then
      echo "[dry-run] systemctl --user daemon-reload"
      echo "[dry-run] systemctl --user enable --now carpc-daynight.timer"
    else
      if systemctl --user daemon-reload 2>/dev/null; then
        systemctl --user enable --now carpc-daynight.timer
      else
        warn "Could not reach systemd --user session bus; enable later with: systemctl --user enable --now carpc-daynight.timer"
      fi
    fi
  else
    warn "systemctl not found; run $USER_BIN_DIR/carpc-daynight auto via cron or startup apps."
  fi

  log "Applying Night Light schedule and current Day/Night theme..."
  if [[ "$DRY_RUN" == "true" ]]; then
    "$REPO_DIR/scripts/carpc-daynight.sh" auto --force --sync-night-light --dry-run --config "$CONFIG_FILE"
  else
    "$USER_BIN_DIR/carpc-daynight" auto --force --sync-night-light --config "$USER_CONFIG_DIR/config.env"
  fi
}

main() {
  if ! command -v gsettings >/dev/null 2>&1; then
    echo "Error: gsettings not found. Run this script on Linux Mint (Cinnamon) or Ubuntu (GNOME)." >&2
    exit 1
  fi

  local desktop
  desktop="$(detect_desktop)"
  log "Detected desktop environment: $desktop (${XDG_CURRENT_DESKTOP:-unknown})"

  backup_current_settings

  if [[ "$desktop" == "cinnamon" ]]; then
    configure_cinnamon_taskbar
  else
    configure_gnome_dock
  fi

  configure_win11_windows "$desktop"
  configure_win11_gestures "$desktop"
  configure_file_explorer "$desktop"
  install_daynight_automation

  log "Done!"
  log "Tip: Test day/night manually anytime with:"
  log "  ~/.local/bin/carpc-daynight night"
  log "  ~/.local/bin/carpc-daynight day"
  log "  ~/.local/bin/carpc-daynight auto --sync-night-light"
  log "  ~/.local/bin/carpc-daynight status"
}

main "$@"
