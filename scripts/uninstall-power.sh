#!/usr/bin/env bash
# Car-PC Power Uninstall / Reset Script
# Restores normal laptop lid-close and battery power behavior.

set -euo pipefail

echo "[carpc-power-uninstall] Stopping and removing power services and rules..."
sudo systemctl disable --now carpc-power-watch.service 2>/dev/null || true
sudo systemctl disable --now carpc-wake-on-ac.service 2>/dev/null || true
sudo rm -f \
  /etc/systemd/system/carpc-power-watch.service \
  /etc/systemd/system/carpc-wake-on-ac.service \
  /etc/udev/rules.d/99-carpc-power.rules \
  /etc/systemd/logind.conf.d/99-carpc-lid.conf \
  /usr/local/bin/carpc-power-watch \
  /run/carpc-power-hold

sudo systemctl daemon-reload
sudo udevadm control --reload-rules

if [[ -w /sys/class/power_supply/ADP1/device/power/wakeup ]]; then
  echo disabled | sudo tee /sys/class/power_supply/ADP1/device/power/wakeup >/dev/null || true
fi

if command -v gsettings >/dev/null 2>&1; then
  if gsettings list-schemas 2>/dev/null | grep -Fx "org.cinnamon.settings-daemon.plugins.power" >/dev/null; then
    gsettings reset org.cinnamon.settings-daemon.plugins.power lid-close-ac-action
    gsettings reset org.cinnamon.settings-daemon.plugins.power lid-close-battery-action
    gsettings reset org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-type
    gsettings reset org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-timeout
    gsettings reset org.cinnamon.settings-daemon.plugins.power sleep-display-ac
    gsettings reset org.cinnamon.settings-daemon.plugins.power idle-dim-ac
  fi
fi

echo "[carpc-power-uninstall] Done! Normal lid and battery power behavior restored."
