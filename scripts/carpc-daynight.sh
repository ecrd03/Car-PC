#!/usr/bin/env bash
# Car-PC Day/Night switcher for Linux Mint (Cinnamon) and Ubuntu (GNOME)
# Switches light/dark themes and keeps Night Light schedule in sync based on time of day.
#
# Usage:
#   carpc-daynight [auto|day|night|status] [--force] [--sync-night-light] [--dry-run] [--config PATH]

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DEFAULT_USER_CONFIG="${XDG_CONFIG_HOME:-$HOME/.config}/car-pc/config.env"
LOCAL_REPO_CONFIG="$(cd "$SCRIPT_DIR/.." 2>/dev/null && pwd)/config.env"

MODE="auto"
FORCE=false
SYNC_NIGHT_LIGHT=false
DRY_RUN=false
CONFIG_FILE=""

usage() {
  cat <<'EOF'
Usage: carpc-daynight [COMMAND] [OPTIONS]

Commands:
  auto      Apply day or night mode based on current local time (default)
  day       Force day (light) mode immediately
  night     Force night (dark) mode immediately
  status    Show current schedule, expected mode, and active desktop settings

Options:
  --force             Re-apply theme even if already in target mode
  --sync-night-light  Also apply Night Light schedule settings
  --dry-run           Print gsettings commands without executing them
  --config PATH       Path to config.env
  -h, --help          Show this help message
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    auto|day|night|status)
      MODE="$1"
      shift
      ;;
    --force)
      FORCE=true
      shift
      ;;
    --sync-night-light)
      SYNC_NIGHT_LIGHT=true
      shift
      ;;
    --dry-run)
      DRY_RUN=true
      shift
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
      echo "Error: Unknown argument: $1" >&2
      usage >&2
      exit 1
      ;;
  esac
done

# Resolve config file
if [[ -z "$CONFIG_FILE" ]]; then
  if [[ -f "$DEFAULT_USER_CONFIG" ]]; then
    CONFIG_FILE="$DEFAULT_USER_CONFIG"
  elif [[ -f "$LOCAL_REPO_CONFIG" ]]; then
    CONFIG_FILE="$LOCAL_REPO_CONFIG"
  fi
fi

# Defaults (overridden by config.env if present)
DAY_START="07:00"
NIGHT_START="19:00"
DAY_COLOR_SCHEME="default"
NIGHT_COLOR_SCHEME="prefer-dark"
DAY_GTK_THEME="Yaru"
NIGHT_GTK_THEME="Yaru-dark"
CINNAMON_DAY_GTK_THEME="Mint-Y-Blue"
CINNAMON_NIGHT_GTK_THEME="Mint-Y-Dark-Blue"
CINNAMON_DAY_SHELL_THEME="Mint-Y-Blue"
CINNAMON_NIGHT_SHELL_THEME="Mint-Y-Dark-Blue"
DAY_ICON_THEME="Papirus"
NIGHT_ICON_THEME="Papirus-Dark"
DAY_WALLPAPER=""
NIGHT_WALLPAPER=""
NIGHT_LIGHT_ENABLED=true
NIGHT_LIGHT_TEMPERATURE=4500
BRIGHTNESS_CONTROL=false
DAY_BRIGHTNESS="100%"
NIGHT_BRIGHTNESS="35%"

if [[ -n "$CONFIG_FILE" && -f "$CONFIG_FILE" ]]; then
  # shellcheck disable=SC1090
  source "$CONFIG_FILE"
fi

# Ensure DBUS_SESSION_BUS_ADDRESS is available when invoked from systemd/cron
ensure_dbus() {
  if [[ -z "${DBUS_SESSION_BUS_ADDRESS:-}" ]]; then
    local uid
    uid="$(id -u)"
    if [[ -S "/run/user/${uid}/bus" ]]; then
      export DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/${uid}/bus"
    fi
  fi
}

detect_desktop() {
  if [[ "${XDG_CURRENT_DESKTOP:-}" == *"Cinnamon"* ]]; then
    echo "cinnamon"
  elif [[ "${XDG_CURRENT_DESKTOP:-}" == *"GNOME"* || "${XDG_CURRENT_DESKTOP:-}" == *"ubuntu"* ]]; then
    echo "gnome"
  elif schema_exists org.cinnamon.desktop.interface && ! schema_exists org.gnome.shell; then
    echo "cinnamon"
  else
    echo "gnome"
  fi
}

parse_hhmm_to_minutes() {
  local value="$1"
  if [[ ! "$value" =~ ^([01]?[0-9]|2[0-3]):([0-5][0-9])$ ]]; then
    echo "Error: Invalid time '$value' (expected HH:MM in 24-hour format)" >&2
    exit 1
  fi
  local hours="${BASH_REMATCH[1]}"
  local mins="${BASH_REMATCH[2]}"
  echo $(( 10#$hours * 60 + 10#$mins ))
}

minutes_to_fractional_hours() {
  local total_mins="$1"
  awk -v m="$total_mins" 'BEGIN { printf "%.4f", m / 60.0 }'
}

determine_expected_mode() {
  local day_mins night_mins now_mins
  day_mins="$(parse_hhmm_to_minutes "$DAY_START")"
  night_mins="$(parse_hhmm_to_minutes "$NIGHT_START")"
  now_mins=$(( 10#$(date +%H) * 60 + 10#$(date +%M) ))

  if (( day_mins < night_mins )); then
    if (( now_mins >= day_mins && now_mins < night_mins )); then
      echo "day"
    else
      echo "night"
    fi
  elif (( day_mins > night_mins )); then
    if (( now_mins >= night_mins && now_mins < day_mins )); then
      echo "night"
    else
      echo "day"
    fi
  else
    echo "day"
  fi
}

schema_exists() {
  local schema="$1"
  gsettings list-schemas 2>/dev/null | grep -Fx "$schema" >/dev/null
}

key_exists() {
  local schema="$1"
  local key="$2"
  schema_exists "$schema" && gsettings list-keys "$schema" 2>/dev/null | grep -Fx "$key" >/dev/null
}

run_gset() {
  local schema="$1"
  local key="$2"
  local val="$3"

  if [[ "$DRY_RUN" == "true" ]]; then
    echo "[dry-run] gsettings set $schema $key $val"
    return 0
  fi

  if ! key_exists "$schema" "$key"; then
    return 0
  fi

  gsettings set "$schema" "$key" "$val"
}

gtk_theme_installed() {
  local theme="$1"
  [[ -d "/usr/share/themes/$theme" || -d "$HOME/.themes/$theme" || -d "${XDG_DATA_HOME:-$HOME/.local/share}/themes/$theme" ]]
}

icon_theme_installed() {
  local theme="$1"
  [[ -d "/usr/share/icons/$theme" || -d "$HOME/.icons/$theme" || -d "${XDG_DATA_HOME:-$HOME/.local/share}/icons/$theme" ]]
}

sync_night_light() {
  local desktop="$1"
  local day_mins night_mins from_hr to_hr
  day_mins="$(parse_hhmm_to_minutes "$DAY_START")"
  night_mins="$(parse_hhmm_to_minutes "$NIGHT_START")"
  from_hr="$(minutes_to_fractional_hours "$night_mins")"
  to_hr="$(minutes_to_fractional_hours "$day_mins")"

  if [[ "$desktop" == "cinnamon" ]]; then
    local c_color="org.cinnamon.settings-daemon.plugins.color"
    if [[ "$NIGHT_LIGHT_ENABLED" == "true" ]]; then
      run_gset "$c_color" night-light-enabled true
      run_gset "$c_color" night-light-schedule-mode "'manual'"
      run_gset "$c_color" night-light-schedule-from "$from_hr"
      run_gset "$c_color" night-light-schedule-to "$to_hr"
      run_gset "$c_color" night-light-temperature "uint32 ${NIGHT_LIGHT_TEMPERATURE}"
    else
      run_gset "$c_color" night-light-enabled false
    fi
  else
    local g_color="org.gnome.settings-daemon.plugins.color"
    if [[ "$NIGHT_LIGHT_ENABLED" == "true" ]]; then
      run_gset "$g_color" night-light-enabled true
      run_gset "$g_color" night-light-schedule-automatic false
      run_gset "$g_color" night-light-schedule-from "$from_hr"
      run_gset "$g_color" night-light-schedule-to "$to_hr"
      run_gset "$g_color" night-light-temperature "uint32 ${NIGHT_LIGHT_TEMPERATURE}"
    else
      run_gset "$g_color" night-light-enabled false
    fi
  fi
}

apply_mode() {
  local target="$1"
  local desktop="$2"
  local color_scheme portal_scheme gtk_theme cin_gtk_theme cin_shell_theme icon_theme wallpaper brightness

  if [[ "$target" == "day" ]]; then
    color_scheme="$DAY_COLOR_SCHEME"
    portal_scheme="prefer-light"
    gtk_theme="$DAY_GTK_THEME"
    cin_gtk_theme="$CINNAMON_DAY_GTK_THEME"
    cin_shell_theme="$CINNAMON_DAY_SHELL_THEME"
    icon_theme="$DAY_ICON_THEME"
    wallpaper="$DAY_WALLPAPER"
    brightness="$DAY_BRIGHTNESS"
  else
    color_scheme="$NIGHT_COLOR_SCHEME"
    portal_scheme="prefer-dark"
    gtk_theme="$NIGHT_GTK_THEME"
    cin_gtk_theme="$CINNAMON_NIGHT_GTK_THEME"
    cin_shell_theme="$CINNAMON_NIGHT_SHELL_THEME"
    icon_theme="$NIGHT_ICON_THEME"
    wallpaper="$NIGHT_WALLPAPER"
    brightness="$NIGHT_BRIGHTNESS"
  fi

  local needs_update=false
  if [[ "$FORCE" == "true" || "$DRY_RUN" == "true" ]]; then
    needs_update=true
  elif [[ "$desktop" == "cinnamon" ]]; then
    local cur_cin_gtk="" cur_portal=""
    if key_exists org.cinnamon.desktop.interface gtk-theme; then
      cur_cin_gtk="$(gsettings get org.cinnamon.desktop.interface gtk-theme 2>/dev/null | tr -d "'" || true)"
    fi
    if key_exists org.x.apps.portal color-scheme; then
      cur_portal="$(gsettings get org.x.apps.portal color-scheme 2>/dev/null | tr -d "'" || true)"
    fi
    if [[ "$cur_cin_gtk" != "$cin_gtk_theme" || "$cur_portal" != "$portal_scheme" ]]; then
      needs_update=true
    fi
  else
    local cur_scheme=""
    if key_exists org.gnome.desktop.interface color-scheme; then
      cur_scheme="$(gsettings get org.gnome.desktop.interface color-scheme 2>/dev/null | tr -d "'" || true)"
    fi
    if [[ "$cur_scheme" != "$color_scheme" ]]; then
      needs_update=true
    fi
  fi

  if [[ "$needs_update" == "true" ]]; then
    if [[ "$desktop" == "cinnamon" ]]; then
      # Switch Cinnamon GTK theme, Cinnamon taskbar/menu shell theme, XApp portal, and GNOME color-scheme
      if [[ -n "$cin_gtk_theme" ]] && { [[ "$DRY_RUN" == "true" ]] || gtk_theme_installed "$cin_gtk_theme"; }; then
        run_gset org.cinnamon.desktop.interface gtk-theme "'$cin_gtk_theme'"
      fi
      if [[ -n "$cin_shell_theme" ]] && { [[ "$DRY_RUN" == "true" ]] || gtk_theme_installed "$cin_shell_theme"; }; then
        run_gset org.cinnamon.theme name "'$cin_shell_theme'"
      fi
      run_gset org.x.apps.portal color-scheme "'$portal_scheme'"
      run_gset org.gnome.desktop.interface color-scheme "'$color_scheme'"
      if [[ -n "$icon_theme" ]] && { [[ "$DRY_RUN" == "true" ]] || icon_theme_installed "$icon_theme"; }; then
        run_gset org.cinnamon.desktop.interface icon-theme "'$icon_theme'"
      fi
      if [[ -n "$wallpaper" && -f "$wallpaper" ]]; then
        run_gset org.cinnamon.desktop.background picture-uri "'file://${wallpaper}'"
        run_gset org.cinnamon.desktop.background picture-options "'zoom'"
      fi
    else
      run_gset org.gnome.desktop.interface color-scheme "'$color_scheme'"
      if [[ -n "$gtk_theme" ]] && { [[ "$DRY_RUN" == "true" ]] || gtk_theme_installed "$gtk_theme"; }; then
        run_gset org.gnome.desktop.interface gtk-theme "'$gtk_theme'"
      fi
      if [[ -n "$icon_theme" ]] && { [[ "$DRY_RUN" == "true" ]] || icon_theme_installed "$icon_theme"; }; then
        run_gset org.gnome.desktop.interface icon-theme "'$icon_theme'"
      fi
      if [[ -n "$wallpaper" && -f "$wallpaper" ]]; then
        run_gset org.gnome.desktop.background picture-uri "'file://${wallpaper}'"
        run_gset org.gnome.desktop.background picture-uri-dark "'file://${wallpaper}'"
      fi
    fi

    if [[ "$BRIGHTNESS_CONTROL" == "true" ]]; then
      if command -v brightnessctl >/dev/null 2>&1; then
        if [[ "$DRY_RUN" == "true" ]]; then
          echo "[dry-run] brightnessctl set $brightness"
        else
          brightnessctl -q set "$brightness" 2>/dev/null || echo "Note: brightnessctl could not adjust backlight." >&2
        fi
      else
        echo "Note: BRIGHTNESS_CONTROL=true but brightnessctl is not installed." >&2
      fi
    fi
  fi

  # Handle Night Light (immediate override for manual day/night commands, or scheduled sync)
  if [[ "$MODE" == "day" ]]; then
    if [[ "$NIGHT_LIGHT_ENABLED" == "true" ]]; then
      if [[ "$desktop" == "cinnamon" ]]; then
        run_gset org.cinnamon.settings-daemon.plugins.color night-light-enabled false
      else
        run_gset org.gnome.settings-daemon.plugins.color night-light-enabled false
      fi
    fi
  elif [[ "$MODE" == "night" ]]; then
    if [[ "$NIGHT_LIGHT_ENABLED" == "true" ]]; then
      if [[ "$desktop" == "cinnamon" ]]; then
        run_gset org.cinnamon.settings-daemon.plugins.color night-light-enabled true
        run_gset org.cinnamon.settings-daemon.plugins.color night-light-schedule-mode "'always'"
        run_gset org.cinnamon.settings-daemon.plugins.color night-light-temperature "uint32 ${NIGHT_LIGHT_TEMPERATURE}"
      else
        run_gset org.gnome.settings-daemon.plugins.color night-light-enabled true
        run_gset org.gnome.settings-daemon.plugins.color night-light-schedule-automatic false
        run_gset org.gnome.settings-daemon.plugins.color night-light-schedule-from 0.0
        run_gset org.gnome.settings-daemon.plugins.color night-light-schedule-to 24.0
        run_gset org.gnome.settings-daemon.plugins.color night-light-temperature "uint32 ${NIGHT_LIGHT_TEMPERATURE}"
      fi
    fi
  elif [[ "$SYNC_NIGHT_LIGHT" == "true" ]]; then
    sync_night_light "$desktop"
  fi
}

print_status() {
  local desktop="$1"
  local expected
  expected="$(determine_expected_mode)"
  echo "Desktop detected: $desktop (${XDG_CURRENT_DESKTOP:-unknown})"
  echo "Config file:      ${CONFIG_FILE:-<built-in defaults>}"
  echo "Current time:     $(date '+%H:%M (%Z)')"
  echo "Day starts:       $DAY_START"
  echo "Night starts:     $NIGHT_START"
  echo "Expected mode:    $expected"

  if [[ "$desktop" == "cinnamon" ]]; then
    if key_exists org.cinnamon.desktop.interface gtk-theme; then
      echo "Cinnamon GTK:     $(gsettings get org.cinnamon.desktop.interface gtk-theme 2>/dev/null || echo 'unknown')"
    fi
    if key_exists org.cinnamon.theme name; then
      echo "Cinnamon Shell:   $(gsettings get org.cinnamon.theme name 2>/dev/null || echo 'unknown')"
    fi
    if key_exists org.x.apps.portal color-scheme; then
      echo "Portal scheme:    $(gsettings get org.x.apps.portal color-scheme 2>/dev/null || echo 'unknown')"
    fi
    if schema_exists org.cinnamon.settings-daemon.plugins.color; then
      local temp_val
      temp_val="$(gsettings get org.cinnamon.settings-daemon.plugins.color night-light-temperature 2>/dev/null || echo 'unknown')"
      echo "Night Light on:   $(gsettings get org.cinnamon.settings-daemon.plugins.color night-light-enabled 2>/dev/null || echo 'unknown')"
      echo "Night Light mode: $(gsettings get org.cinnamon.settings-daemon.plugins.color night-light-schedule-mode 2>/dev/null || echo 'unknown')"
      echo "Night Light from: $(gsettings get org.cinnamon.settings-daemon.plugins.color night-light-schedule-from 2>/dev/null || echo 'unknown')h"
      echo "Night Light to:   $(gsettings get org.cinnamon.settings-daemon.plugins.color night-light-schedule-to 2>/dev/null || echo 'unknown')h"
      echo "Night Light temp: ${temp_val#uint32 }K"
    fi
  else
    if schema_exists org.gnome.desktop.interface; then
      echo "GNOME scheme:     $(gsettings get org.gnome.desktop.interface color-scheme 2>/dev/null || echo 'unknown')"
      echo "GTK theme:        $(gsettings get org.gnome.desktop.interface gtk-theme 2>/dev/null || echo 'unknown')"
    fi
    if schema_exists org.gnome.settings-daemon.plugins.color; then
      local temp_val
      temp_val="$(gsettings get org.gnome.settings-daemon.plugins.color night-light-temperature 2>/dev/null || echo 'unknown')"
      echo "Night Light on:   $(gsettings get org.gnome.settings-daemon.plugins.color night-light-enabled 2>/dev/null || echo 'unknown')"
      echo "Night Light auto: $(gsettings get org.gnome.settings-daemon.plugins.color night-light-schedule-automatic 2>/dev/null || echo 'unknown')"
      echo "Night Light from: $(gsettings get org.gnome.settings-daemon.plugins.color night-light-schedule-from 2>/dev/null || echo 'unknown')h"
      echo "Night Light to:   $(gsettings get org.gnome.settings-daemon.plugins.color night-light-schedule-to 2>/dev/null || echo 'unknown')h"
      echo "Night Light temp: ${temp_val#uint32 }K"
    fi
  fi
}

ensure_dbus

if ! command -v gsettings >/dev/null 2>&1; then
  echo "Error: gsettings not found. This script requires Linux Mint (Cinnamon) or Ubuntu (GNOME)." >&2
  exit 1
fi

DESKTOP="$(detect_desktop)"

case "$MODE" in
  status)
    print_status "$DESKTOP"
    ;;
  auto)
    TARGET="$(determine_expected_mode)"
    apply_mode "$TARGET" "$DESKTOP"
    ;;
  day|night)
    FORCE=true
    apply_mode "$MODE" "$DESKTOP"
    ;;
esac
