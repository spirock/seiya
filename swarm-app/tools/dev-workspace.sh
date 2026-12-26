#!/bin/sh
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
app="$root/target/seiya-dev/Contents"
build="${CARGO_TARGET_DIR:-"$root/target"}"
mkdir -p "$app/MacOS"
if [ ! -x "$app/Resources/tools/seiya-tools" ] || [ ! -x "$app/Resources/tools/rg" ] || [ "$root/swarm-app/tools/main.ts" -nt "$app/Resources/tools/seiya-tools" ]; then
    python3 "$root/swarm-app/tools/build.py" --output "$app/Resources/tools"
fi
cargo build --locked --manifest-path "$root/Cargo.toml" --target-dir "$build" \
    -p seiya-server --bin seiya-desktop
# Publish a new executable rather than copying over a running Mach-O.
candidate="$(mktemp "$app/MacOS/.seiya-desktop.XXXXXX")"
trap 'rm -f "$candidate"' EXIT
cp "$build/debug/seiya-desktop" "$candidate"
chmod 755 "$candidate"
mv -f "$candidate" "$app/MacOS/seiya-desktop"
trap - EXIT
exec "$app/MacOS/seiya-desktop" --dev-workspace
