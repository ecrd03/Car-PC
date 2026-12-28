#!/usr/bin/env bash
set -euo pipefail
# Official Linux x86-64 portable release, pinned with its GitHub asset digest.
name=scrcpy-linux-x86_64-v5.1
dest="$HOME/.local/share/carpc"
mkdir -p "$dest"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -fsSL "https://github.com/Genymobile/scrcpy/releases/download/v5.1/$name.tar.gz" -o "$tmp/maps.tar.gz"
echo "2baf9aa7ce484f23fea9acde48dc9d339a271c04ba36df301a6741ffa96e769e  $tmp/maps.tar.gz" | sha256sum -c
tar -C "$tmp" -xzf "$tmp/maps.tar.gz"
cp -a "$tmp/$name" "$dest/"
"$dest/$name/scrcpy" --version
