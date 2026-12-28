#!/usr/bin/env bash
# Only launch for the touchscreen selected when the service was installed.
set -eu
dir="$HOME/.local/share/carpc/phone"
export PATH="$dir/usr/bin:$PATH"
export LD_LIBRARY_PATH="$dir/usr/lib/x86_64-linux-gnu:$dir/usr/lib/x86_64-linux-gnu/android"
export DISPLAY="${DISPLAY:-:0}"
export CARPC_USB_SERIAL="${1:?USB serial required}"
launcher="$(dirname "$(realpath "$0")")/phone-session.sh"
while :; do
    if ! systemctl --user is-active --quiet carpc-phone.service &&
       [[ $(timeout 5 adb -d get-serialno 2>/dev/null) == "$CARPC_USB_SERIAL" ]]; then
        "$launcher" || true
        sleep 10
    fi
    sleep 3
done
