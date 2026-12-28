#!/usr/bin/env bash
# Share internet only with the configured dashboard phone.
set -eu
serial=${1:?USB serial required}
base="$HOME/.local/share/carpc"
export PATH="$base/phone/usr/bin:$PATH"
export LD_LIBRARY_PATH="$base/phone/usr/lib/x86_64-linux-gnu:$base/phone/usr/lib/x86_64-linux-gnu/android"
cd "$base/gnirehtet"
# Keep loopback, LANs (including Backup), and multicast on Android.
routes=$(python3 - <<'PY'
from ipaddress import ip_network
nets = [ip_network("0.0.0.0/0")]
for local in ("0.0.0.0/8", "10.0.0.0/8", "127.0.0.0/8", "169.254.0.0/16",
              "172.16.0.0/12", "192.168.0.0/16", "224.0.0.0/3"):
    subnet = ip_network(local)
    parent = next(n for n in nets if subnet.subnet_of(n))
    nets.remove(parent)
    nets.extend(parent.address_exclude(subnet))
print(",".join(map(str, nets)))
PY
)
adb -s "$serial" wait-for-usb-device
# Reattach our existing VPN after USB disconnect. Leave other VPNs alone.
vpn=$(adb -s "$serial" shell dumpsys connectivity | sed -n '/NetworkAgentInfo.*VPN CONNECTED/p')
owner=$(adb -s "$serial" shell cmd package list packages -U com.genymobile.gnirehtet |
    sed -n 's/^package:com.genymobile.gnirehtet uid:\([0-9]*\).*/\1/p')
[[ -n $owner ]] || { echo "Gnirehtet is missing"; exit 1; }
if [[ -n $vpn && ! $vpn =~ OwnerUid:[[:space:]]${owner}([^0-9]|$) ]]; then
    echo "Another VPN is active. Skipping USB internet."
    exit 0
fi
./gnirehtet relay >/dev/null 2>&1 &
relay=$!
sleep 0.5
kill -0 "$relay"
if [[ -n $vpn ]]; then
    ./gnirehtet tunnel "$serial" >/dev/null
else
    ./gnirehtet start "$serial" -r "$routes" >/dev/null
fi
adb -s "$serial" wait-for-usb-disconnect &
wait -n "$relay" "$!"
