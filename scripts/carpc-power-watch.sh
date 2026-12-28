#!/usr/bin/env bash
# Car-PC Power Watcher Daemon
# Keeps the laptop running with lid closed while on AC/charger power,
# suspends automatically after UNPLUG_SLEEP_DELAY_SEC when not charging,
# and ensures hardware ACPI wake-on-AC (ADP1) is always enabled before sleep.

set -euo pipefail

UNPLUG_SLEEP_DELAY_SEC="${UNPLUG_SLEEP_DELAY_SEC:-15}"
BOOT_BATTERY_GRACE_SEC="${BOOT_BATTERY_GRACE_SEC:-30}"
HOLD_FILE="/run/carpc-power-hold"

log_msg() {
  logger -t carpc-power "$*" 2>/dev/null || true
  printf '[carpc-power] %s\n' "$*"
}

find_mains_dir() {
  local d
  for d in /sys/class/power_supply/*; do
    if [[ -r "$d/type" && "$(cat "$d/type" 2>/dev/null)" == "Mains" ]]; then
      echo "$d"
      return 0
    fi
  done
  return 1
}

is_charging() {
  local mains="$1"
  [[ -r "$mains/online" && "$(cat "$mains/online" 2>/dev/null)" == "1" ]]
}

enable_ac_wakeup() {
  local mains="$1"
  local wake_file="$mains/device/power/wakeup"
  if [[ -w "$wake_file" ]]; then
    if [[ "$(cat "$wake_file" 2>/dev/null)" != "enabled" ]]; then
      echo enabled > "$wake_file" 2>/dev/null || true
      log_msg "Enabled ACPI wakeup on $wake_file"
    fi
  fi
  # Ensure /proc/acpi/wakeup shows ADP1 enabled if sysfs didn't flip it
  if [[ -w /proc/acpi/wakeup ]] && grep -Eq '^ADP1[[:space:]].*\*disabled' /proc/acpi/wakeup 2>/dev/null; then
    echo ADP1 > /proc/acpi/wakeup 2>/dev/null || true
    log_msg "Enabled ADP1 in /proc/acpi/wakeup"
  fi
}

MAINS_DIR="$(find_mains_dir || true)"
if [[ -z "$MAINS_DIR" ]]; then
  log_msg "ERROR: No Mains power_supply found under /sys/class/power_supply"
  exit 1
fi

enable_ac_wakeup "$MAINS_DIR"
log_msg "Watching AC power at $MAINS_DIR (unplug delay=${UNPLUG_SLEEP_DELAY_SEC}s, boot battery grace=${BOOT_BATTERY_GRACE_SEC}s)"

unplugged_secs=0
was_charging=false
if is_charging "$MAINS_DIR"; then
  was_charging=true
  current_delay="$UNPLUG_SLEEP_DELAY_SEC"
else
  current_delay="$BOOT_BATTERY_GRACE_SEC"
  log_msg "Started on battery; will suspend in ${current_delay}s unless charger is connected or $HOLD_FILE exists"
fi

while true; do
  sleep 1

  if [[ -f "$HOLD_FILE" ]]; then
    unplugged_secs=0
    continue
  fi

  if is_charging "$MAINS_DIR"; then
    if [[ "$was_charging" == "false" ]]; then
      log_msg "Charger connected (online=1); staying awake."
      was_charging=true
    fi
    unplugged_secs=0
    current_delay="$UNPLUG_SLEEP_DELAY_SEC"
  else
    if [[ "$was_charging" == "true" ]]; then
      log_msg "Charger disconnected (online=0); suspending in ${UNPLUG_SLEEP_DELAY_SEC}s unless power returns."
      was_charging=false
      unplugged_secs=0
      current_delay="$UNPLUG_SLEEP_DELAY_SEC"
    fi

    unplugged_secs=$((unplugged_secs + 1))
    if (( unplugged_secs >= current_delay )); then
      # Final re-check right before suspending
      if ! is_charging "$MAINS_DIR" && [[ ! -f "$HOLD_FILE" ]]; then
        enable_ac_wakeup "$MAINS_DIR"
        log_msg "Not charging for ${unplugged_secs}s; suspending now."
        systemctl suspend || log_msg "WARNING: systemctl suspend returned non-zero"
        # After resuming from sleep, reset counters and wait briefly for power state to settle
        unplugged_secs=0
        sleep 3
        if is_charging "$MAINS_DIR"; then
          was_charging=true
          current_delay="$UNPLUG_SLEEP_DELAY_SEC"
          log_msg "Resumed on AC charger power; staying awake."
        else
          was_charging=false
          current_delay="$BOOT_BATTERY_GRACE_SEC"
          log_msg "Resumed on battery; will suspend in ${current_delay}s unless charger is connected."
        fi
      fi
    fi
  fi
done
