#!/usr/bin/env bash
# Run manually or via phone-watch.sh. Start gpsdRelay on the phone first.
# Stop with systemctl --user stop carpc-phone
set -euo pipefail
if [[ ${1:-} != --session ]]; then
    exec systemd-run --user --unit=carpc-phone --collect --property=TimeoutStopSec=8 --setenv=CARPC_USB_SERIAL="${CARPC_USB_SERIAL:-}" --setenv=DISPLAY="$DISPLAY" "$(realpath "$0")" --session
fi
umask 077
host_display=${DISPLAY:?}
host_auth=${XAUTHORITY:-$HOME/.Xauthority}
export DISPLAY=:91 XAUTHORITY="$XDG_RUNTIME_DIR/carpc-phone.xauth"
[[ ! -e /tmp/.X11-unix/X91 ]] || { echo "Display :91 is occupied" >&2; exit 1; }
dir="$HOME/.local/share/carpc/phone"
export PATH="$dir/usr/bin:$dir/usr/sbin:$PATH"
export LD_LIBRARY_PATH="$dir/usr/lib/x86_64-linux-gnu:$dir/usr/lib/x86_64-linux-gnu/android"
serial=$(adb -d get-serialno)
[[ -z ${CARPC_USB_SERIAL:-} || $serial == "$CARPC_USB_SERIAL" ]]
phone() { adb -s "$serial" "$@"; }
[[ $(phone get-state) == device ]]
password="$XDG_RUNTIME_DIR/carpc-phone.pass"
python3 -c 'import secrets; print(secrets.token_hex(4))' > "$password"
forward=
reverse=
cleanup() {
    if [[ -n $forward ]]; then phone forward --remove "tcp:$forward" || true; fi
    if [[ -n $reverse ]]; then phone reverse --remove tcp:5901 || true; fi
    rm -f "$password" "$XAUTHORITY"
    jobs -pr | xargs -r kill || true
}
trap cleanup EXIT
trap 'exit 0' TERM INT
# gpsdRelay listens on Android loopback. Retry when the phone app restarts.
forward=$(phone forward tcp:0 tcp:5017)
gpsd -N -n -b udp://127.0.0.1:5018 &
(
    while true; do
        socat -u "TCP4:127.0.0.1:$forward" UDP4-SENDTO:127.0.0.1:5018 || true
        sleep 3
    done
) &
# Keep phone input, Chrome child windows and screen capture off the laptop X server.
xauth -f "$XAUTHORITY" add "$DISPLAY" . "$(mcookie)"
# AVNC normally reserves 92 px for the camera. Respect its full-bleed option
# when Android reports the entire panel for the landscape viewer.
width=2308
viewer_width=$(phone shell dumpsys window windows | awk '
    /Window #[0-9]+ Window\{/ { viewer = /com.gaurav.avnc.*VncActivity/ }
    viewer && /Requested w=(2308|2400) h=1080/ {
        split($2, size, "="); print size[2]; viewer = 0
    }' | head -n 1) || true
if [[ "$viewer_width" == 2400 ]]; then width=2400; fi
# Keep the viewer aspect ratio while cutting the USB framebuffer by 56%.
width=$(( (width + 1) / 3 * 2 ))
Xvfb "$DISPLAY" -screen 0 "${width}x720x24" -auth "$XAUTHORITY" -nolisten tcp -noreset &
xpid=$!
for _ in {1..50}; do
    kill -0 "$xpid"
    if xdpyinfo >/dev/null 2>&1; then break; fi
    sleep 0.1
done
xdpyinfo >/dev/null
XDG_DATA_DIRS="$dir/usr/share:/usr/share" openbox --sm-disable --config-file "$dir/etc/xdg/openbox/rc.xml" &
for _ in {1..50}; do
    if wmctrl -m 2>/dev/null | grep -q Openbox; then break; fi
    sleep 0.1
done
wmctrl -m | grep -q Openbox
# Close only the laptop Car PC window so Chrome can release its dashboard profiles.
host() { DISPLAY="$host_display" XAUTHORITY="$host_auth" "$@"; }
if host wmctrl -lx 2>/dev/null | grep -q ' carpc.carpc '; then
    host wmctrl -xc carpc.carpc
    for _ in {1..50}; do
        if ! host wmctrl -lx 2>/dev/null | grep -q ' carpc.carpc '; then break; fi
        sleep 0.1
    done
    if host wmctrl -lx 2>/dev/null | grep -q ' carpc.carpc '; then exit 1; fi
    # Chrome can outlive the embedded window and redirect the new app to the laptop.
    for profile in spotify maps; do
        profile_dir="$HOME/.local/share/carpc/$profile"
        lock=$(readlink "$profile_dir/SingletonLock") || continue
        pid=${lock##*-}
        [[ "$pid" =~ ^[0-9]+$ ]] || continue
        if [[ $(readlink "/proc/$pid/exe") == /opt/google/chrome/chrome ]] &&
           [[ " $(ps -ww -p "$pid" -o args=) " == *" --user-data-dir=$profile_dir "* ]]; then
            echo "Closing dashboard $profile"
            kill -TERM "$pid" || true
        fi
    done
    sleep 2
fi
CARPC_PHONE_SERIAL="$serial" CARPC_NOTE20=1 "$HOME/.local/bin/carpc" --fullscreen &
x11vnc -norc -display "$DISPLAY" -auth "$XAUTHORITY" -localhost -no6 -rfbport 5901 -passwdfile "$password" -forever -quiet \
    -wait 8 -defer 8 -allinput -nowireframe -noscrollcopyrect &
phone reverse --no-rebind tcp:5901 tcp:5901
reverse=1
phone wait-for-disconnect &
mapfile -t services < <(jobs -pr)
sleep 1
for pid in "${services[@]}"; do kill -0 "$pid"; done
phone shell am start -a android.intent.action.VIEW -d vnc://127.0.0.1:5901 com.gaurav.avnc
host zenity --text-info --title="Temporary AVNC password for Car PC" --filename="$password" --width=400 --height=160 &
wait -n "${services[@]}"
