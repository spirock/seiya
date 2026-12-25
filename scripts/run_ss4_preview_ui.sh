#!/bin/sh
# SS4 UI smoke test with Playwright against the ephemeral preview server.
# No installer, no models, no changes to the installed app.
set -eu
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
TARGET="${CARGO_TARGET_DIR:-$ROOT/target}"
BIN="$TARGET/release/seiya-desktop"
CHROMIUM="${CHROMIUM_EXECUTABLE:-$HOME/Library/Caches/ms-playwright/chromium_headless_shell-1248/chrome-headless-shell-mac-arm64/chrome-headless-shell}"
LOG="$TMPDIR/seiya-ss4-preview.log"

[ -x "$BIN" ] || { echo 'Compila primero: cargo build --release -p seiya-server --bin seiya-desktop' >&2; exit 1; }
[ -x "$CHROMIUM" ] || { echo "Chromium de Playwright no disponible: $CHROMIUM" >&2; exit 1; }

"$BIN" --preview > "$LOG" 2>&1 &
pid=$!
cleanup() { kill "$pid" 2>/dev/null || true; }
trap cleanup EXIT
for _ in $(seq 1 40); do
  grep -q 'http://127.0.0.1:8016/session/' "$LOG" 2>/dev/null && break
  sleep 0.25
done
url=$(grep -o 'http://127.0.0.1:8016/session/[a-f0-9]*' "$LOG" | head -1)
[ -n "$url" ] || { cat "$LOG" >&2; exit 1; }
SEIYA_PREVIEW_URL="$url" CHROMIUM_EXECUTABLE="$CHROMIUM" \
  node "$ROOT/tests/ui_ss4_preview.cjs"
