#!/usr/bin/env bash
# Car-PC Linux UI Uninstall / Reset Script (Linux Mint Cinnamon & Ubuntu GNOME)
# Stops and removes the automatic day/night timer and resets modified desktop UI keys to defaults.

set -euo pipefail

DRY_RUN=false
if [[ "${1:-}" == "--dry-run" ]]; then
  DRY_RUN=true
fi

USER_CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/car-pc"
USER_BIN_DIR="$HOME/.local/bin"
USER_SYSTEMD_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"

log() {
  printf '[car-pc] %s\n' "$*"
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

greset_if_exists() {
  local schema="$1"
  local key="$2"
  local schemadir="${3:-}"
  if [[ "$DRY_RUN" == "true" ]]; then
    if [[ -n "$schemadir" ]]; then
      echo "[dry-run] gsettings --schemadir $schemadir reset $schema $key"
    else
      echo "[dry-run] gsettings reset $schema $key"
    fi
    return 0
  fi
  if [[ -n "$schemadir" ]]; then
    if gsettings --schemadir "$schemadir" list-keys "$schema" 2>/dev/null | grep -Fx "$key" >/dev/null; then
      gsettings --schemadir "$schemadir" reset "$schema" "$key"
    fi
  elif schema_exists "$schema"; then
    if gsettings list-keys "$schema" 2>/dev/null | grep -Fx "$key" >/dev/null; then
      gsettings reset "$schema" "$key"
    fi
  fi
}

log "Disabling and removing systemd user timer/service..."
if command -v systemctl >/dev/null 2>&1; then
  run_cmd systemctl --user disable --now carpc-daynight.timer || true
fi
run_cmd rm -f "$USER_SYSTEMD_DIR/carpc-daynight.timer" "$USER_SYSTEMD_DIR/carpc-daynight.service"
if command -v systemctl >/dev/null 2>&1; then
  run_cmd systemctl --user daemon-reload || true
fi

log "Removing installed carpc-daynight binary..."
run_cmd rm -f "$USER_BIN_DIR/carpc-daynight"

if [[ "${XDG_CURRENT_DESKTOP:-}" == *"Cinnamon"* ]] || { schema_exists org.cinnamon && ! schema_exists org.gnome.shell; }; then
  log "Resetting Linux Mint Cinnamon panel, window behavior, theme, and Night Light..."
  greset_if_exists org.cinnamon enabled-applets
  greset_if_exists org.cinnamon panels-height
  greset_if_exists org.cinnamon panel-zone-icon-sizes
  greset_if_exists org.cinnamon panel-zone-symbolic-icon-sizes
  greset_if_exists org.cinnamon panels-autohide
  greset_if_exists org.cinnamon.muffin center-new-windows
  greset_if_exists org.cinnamon.muffin edge-tiling
  greset_if_exists org.cinnamon.muffin tile-maximize
  greset_if_exists org.cinnamon.desktop.interface gtk-theme
  greset_if_exists org.cinnamon.desktop.interface icon-theme
  greset_if_exists org.cinnamon.desktop.interface cursor-theme
  greset_if_exists org.cinnamon.desktop.interface cursor-size
  greset_if_exists org.cinnamon.desktop.interface enable-animations
  greset_if_exists org.cinnamon.desktop.background picture-uri
  greset_if_exists org.cinnamon.theme name
  greset_if_exists org.x.apps.portal color-scheme
  greset_if_exists org.gnome.desktop.interface color-scheme
  for key in enabled swipe-percent-threshold pinch-percent-threshold \
    swipe-up-2 swipe-down-2 swipe-left-2 swipe-right-2 \
    swipe-up-3 swipe-down-3 swipe-left-3 swipe-right-3 tap-3 \
    swipe-up-4 swipe-down-4 swipe-left-4 swipe-right-4 tap-4; do
    greset_if_exists org.cinnamon.gestures "$key"
  done
  for key in night-light-enabled night-light-schedule-mode night-light-schedule-from \
    night-light-schedule-to night-light-temperature; do
    greset_if_exists org.cinnamon.settings-daemon.plugins.color "$key"
  done
else
  log "Resetting Ubuntu GNOME Dock, window controls, and Night Light settings to defaults..."
  DOCK_SCHEMADIR=""
  if ! schema_exists org.gnome.shell.extensions.dash-to-dock; then
    if [[ -d /usr/share/gnome-shell/extensions/ubuntu-dock@ubuntu.com/schemas ]]; then
      DOCK_SCHEMADIR="/usr/share/gnome-shell/extensions/ubuntu-dock@ubuntu.com/schemas"
    fi
  fi

  for key in dock-position extend-height show-show-apps-button show-apps-at-top \
    dash-max-icon-size icon-size-fixed dock-fixed autohide show-trash show-mounts \
    custom-theme-shrink click-action running-indicator-style transparency-mode background-opacity; do
    greset_if_exists org.gnome.shell.extensions.dash-to-dock "$key" "$DOCK_SCHEMADIR"
  done

  greset_if_exists org.gnome.desktop.wm.preferences button-layout
  greset_if_exists org.gnome.mutter center-new-windows
  greset_if_exists org.gnome.mutter edge-tiling
  greset_if_exists org.gnome.desktop.interface enable-hot-corners
  greset_if_exists org.gnome.desktop.interface color-scheme
  greset_if_exists org.gnome.desktop.interface gtk-theme

  for key in night-light-enabled night-light-schedule-automatic night-light-schedule-from \
    night-light-schedule-to night-light-temperature; do
    greset_if_exists org.gnome.settings-daemon.plugins.color "$key"
  done

  if command -v gnome-extensions >/dev/null 2>&1; then
    run_cmd gnome-extensions disable dash-to-panel@jderose9.github.com || true
    run_cmd gnome-extensions enable ubuntu-dock@ubuntu.com || true
  fi

  if command -v xdg-mime >/dev/null 2>&1 && [[ -f /usr/share/applications/org.gnome.Nautilus.desktop ]]; then
    run_cmd xdg-mime default org.gnome.Nautilus.desktop inode/directory
  fi
fi

log "Uninstall complete. (Backup preserved in $USER_CONFIG_DIR/backup-gsettings.txt if present.)"
