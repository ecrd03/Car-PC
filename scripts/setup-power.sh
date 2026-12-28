#!/usr/bin/env bash
# Car-PC Power Setup for Linux Mint (Cinnamon) & Ubuntu
# 1. Keeps the laptop running with the lid closed (for phone/touchscreen Car-PC use)
# 2. Puts the laptop to sleep automatically when unplugged / not charging
# 3. Enables hardware ACPI wake-on-AC (ADP1) so plugging in the charger wakes it back up
#
# Usage:
#   ./scripts/setup-power.sh [--delay SECONDS]

set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
CONFIG_FILE="$REPO_DIR/config.env"
UNPLUG_SLEEP_DELAY_SEC=15
BOOT_BATTERY_GRACE_SEC=30

if [[ -f "$CONFIG_FILE" ]]; then
  # shellcheck disable=SC1090
  source "$CONFIG_FILE"
fi

while [[ $# -gt 0 ]]; do
  case "$1" in
    --delay)
      UNPLUG_SLEEP_DELAY_SEC="$2"
      shift 2
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 1
      ;;
  esac
done

log() {
  printf '[carpc-power-setup] %s\n' "$*"
}

# 1. Configure user desktop power settings (Cinnamon & GNOME) so closing the lid never sleeps
log "Configuring desktop power settings (stay awake with lid closed & on AC power)..."
if command -v gsettings >/dev/null 2>&1; then
  if gsettings list-schemas 2>/dev/null | grep -Fx "org.cinnamon.settings-daemon.plugins.power" >/dev/null; then
    gsettings set org.cinnamon.settings-daemon.plugins.power lid-close-ac-action "'nothing'"
    gsettings set org.cinnamon.settings-daemon.plugins.power lid-close-battery-action "'nothing'"
    gsettings set org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-type "'nothing'"
    gsettings set org.cinnamon.settings-daemon.plugins.power sleep-inactive-ac-timeout 0
    gsettings set org.cinnamon.settings-daemon.plugins.power sleep-display-ac 0
    gsettings set org.cinnamon.settings-daemon.plugins.power idle-dim-ac false
  fi
  if gsettings list-schemas 2>/dev/null | grep -Fx "org.gnome.settings-daemon.plugins.power" >/dev/null; then
    gsettings set org.gnome.settings-daemon.plugins.power sleep-inactive-ac-type "'nothing'"
  fi
fi

# 2. Configure systemd-logind so lid close is ignored even at lock/login screen
log "Configuring systemd-logind to ignore lid switch..."
sudo mkdir -p /etc/systemd/logind.conf.d
sudo tee /etc/systemd/logind.conf.d/99-carpc-lid.conf >/dev/null <<'EOF'
[Login]
HandleLidSwitch=ignore
HandleLidSwitchExternalPower=ignore
HandleLidSwitchDocked=ignore
EOF

# 3. Install power watcher script
log "Installing /usr/local/bin/carpc-power-watch..."
sudo install -m 0755 "$REPO_DIR/scripts/carpc-power-watch.sh" /usr/local/bin/carpc-power-watch

# 4. Install udev rule to keep ADP1 hardware wake-on-AC enabled
log "Installing udev wake-on-AC rule (/etc/udev/rules.d/99-carpc-power.rules)..."
sudo tee /etc/udev/rules.d/99-carpc-power.rules >/dev/null <<'EOF'
# Keep MacBook Pro MagSafe AC adapter (ADP1 / ACPI0003) enabled as an ACPI wake source
ACTION=="add|change", SUBSYSTEM=="power_supply", ATTR{type}=="Mains", ATTR{device/power/wakeup}="enabled"
ACTION=="add|change", SUBSYSTEM=="acpi", KERNEL=="ACPI0003:00", ATTR{power/wakeup}="enabled"
EOF

# 5. Install systemd boot/pre-sleep wake-on-AC service + power watcher service
log "Installing systemd services (carpc-wake-on-ac & carpc-power-watch)..."
sudo tee /etc/systemd/system/carpc-wake-on-ac.service >/dev/null <<'EOF'
[Unit]
Description=Enable ACPI wake-on-AC charger (ADP1) for Car-PC
Before=sleep.target
After=local-fs.target

[Service]
Type=oneshot
ExecStart=/bin/sh -c 'for d in /sys/class/power_supply/*; do [ -r "$d/type" ] && [ "$(cat "$d/type")" = "Mains" ] && [ -w "$d/device/power/wakeup" ] && echo enabled > "$d/device/power/wakeup"; done; grep -Eq "^ADP1[[:space:]].*\\*disabled" /proc/acpi/wakeup 2>/dev/null && echo ADP1 > /proc/acpi/wakeup || true'

[Install]
WantedBy=multi-user.target sleep.target
EOF

sudo tee /etc/systemd/system/carpc-power-watch.service >/dev/null <<EOF
[Unit]
Description=Car-PC Auto-Suspend on Unplug & Wake-on-AC Watcher
After=multi-user.target carpc-wake-on-ac.service

[Service]
Type=simple
Environment=UNPLUG_SLEEP_DELAY_SEC=${UNPLUG_SLEEP_DELAY_SEC}
Environment=BOOT_BATTERY_GRACE_SEC=${BOOT_BATTERY_GRACE_SEC}
ExecStart=/usr/local/bin/carpc-power-watch
Restart=always
RestartSec=3

[Install]
WantedBy=multi-user.target
EOF

# 6. Enable services, trigger udev, and activate ADP1 wakeup immediately
log "Activating services and enabling ADP1 hardware wakeup..."
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=power_supply --subsystem-match=acpi
sudo systemctl daemon-reload
sudo systemctl enable --now carpc-wake-on-ac.service
sudo systemctl enable --now carpc-power-watch.service
# Gently reload logind config if supported (never restart logind inside a live desktop session)
sudo systemctl reload systemd-logind 2>/dev/null || true

log "Done! Current power status:"
echo "  ADP1 sysfs wakeup: $(cat /sys/class/power_supply/ADP1/device/power/wakeup 2>/dev/null || echo unknown)"
grep -E '^(ADP1|LID0|XHC1)[[:space:]]' /proc/acpi/wakeup 2>/dev/null || true
echo "  carpc-power-watch: $(systemctl is-active carpc-power-watch.service || true)"
log "Tip: To temporarily prevent battery sleep while working unplugged, run:"
log "  sudo touch /run/carpc-power-hold   (remove with: sudo rm -f /run/carpc-power-hold)"
