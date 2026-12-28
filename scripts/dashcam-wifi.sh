#!/usr/bin/env bash
# The dashboard holds stdin open for the lifetime of the Dashcam screen.
set -eu
# The USB touchscreen has its own Wi-Fi link to the camera.
[[ -z ${CARPC_PHONE_SERIAL:-} ]] || exit 0
nmcli -g connection.id connection show carpc-backup >/dev/null 2>&1 || exit 0
exec 9>"${XDG_RUNTIME_DIR:?}/carpc-dashcam.lock"
flock 9
active() { nmcli -g GENERAL.CONNECTION device show wlp3s0; }
case "$(active)" in
    'Auto Eric'|carpc-backup|--|'') ;;
    *) exit 0 ;; # Leave other user-selected networks alone.
esac
restore() {
    case "$(active)" in
        carpc-backup|--|'') nmcli -w 45 connection up 'Auto Eric' ;;
    esac
}
trap restore EXIT
trap 'exit 0' TERM INT HUP
if [[ $(active) != carpc-backup ]]; then
    nmcli -g SSID device wifi list ifname wlp3s0 --rescan yes | grep -Fx Backup >/dev/null || exit 1
    nmcli -w 20 connection up carpc-backup
fi
cat >/dev/null
