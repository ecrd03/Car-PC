#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.cargo/bin:$PATH"
base="$HOME/.local"
mkdir -p "$base/bin" "$base/share/carpc"
# Serialize installs, then build from the current tree after acquiring the lock.
exec 9>"$base/share/carpc/install.lock"
flock 9
source_hash() {
  find Cargo.toml Cargo.lock app crates assets scripts/dashcam-wifi.sh scripts/install-app.sh -type f -print0 |
    LC_ALL=C sort -z | xargs -0 sha256sum | sha256sum | cut -d' ' -f1
}
if [[ ${1:-} == --check ]]; then
  [[ $(source_hash) == "$(cat "$base/share/carpc/source.sha256")" ]] &&
    cmp target/release/carpc "$base/bin/carpc" || { echo "Car PC needs a rebuild" >&2; exit 1; }
  echo "Car PC matches the workspace"
  exit 0
fi
before=$(source_hash)
cargo build --release --locked -p carpc
stage=$(mktemp "$base/bin/.carpc.XXXXXXXX")
trap 'unlink "$stage" 2>/dev/null || true' EXIT
install -m755 target/release/carpc "$stage"
if [[ $(source_hash) != "$before" ]]; then
  echo "Sources changed during the build. Run the installer again." >&2
  exit 1
fi
if cmp -s "$stage" "$base/bin/carpc"; then
  unlink "$stage"
else
  mv -f "$stage" "$base/bin/carpc"
fi
trap - EXIT
install -Dm644 assets/carpc.svg "$base/share/icons/carpc.svg"
mkdir -p "$base/share/applications"
entry="$base/share/applications/carpc.desktop"
cat > "$entry" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Car PC
Comment=Lexus IS 300 dashboard
Exec="$base/bin/carpc"
Icon=$base/share/icons/carpc.svg
Terminal=false
Categories=Utility;
StartupWMClass=carpc
DESKTOP
desktop-file-validate "$entry"
printf '%s\n' "$before" > "$base/share/carpc/source.sha256"
