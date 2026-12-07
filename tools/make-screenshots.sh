#!/bin/sh
# Regenerates docs/screenshots/{en,de}/*.png with the debug-only screenshot hook and the fake
# ntfy server (demo data, no real hosts). Needs python3; writes scratch files to .tools/.
# Usage: sh tools/make-screenshots.sh
set -e
cd "$(dirname "$0")/.."
ROOT=$(pwd)
T="$ROOT/.tools/shots"
rm -rf "$T"
mkdir -p "$T"
python3 tools/fake_ntfy.py 18080 --last="Server down" 2>"$T/fake.log" &
FAKE=$!
trap 'kill $FAKE 2>/dev/null || true' EXIT
sleep 1
cargo build -q
for lang in en de; do
  mkdir -p "$T/xdg-$lang/ntfy-desktop-native" "docs/screenshots/$lang"
  # An alias instead of the address keeps the host out of the picture.
  cat > "$T/xdg-$lang/ntfy-desktop-native/config.toml" <<CFG
language = "$lang"
popup = false

[[servers]]
name = "Home server"
url = "http://127.0.0.1:18080"
topics = ["alerts", "backups"]
CFG
  shot() { # name theme [settings tab]
    rm -rf "$T/data"
    env NTFY_SCREENSHOT="$T/$1.ppm" NTFY_THEME="$2" ${3:+NTFY_DEBUG_TAB=$3} \
      XDG_CONFIG_HOME="$T/xdg-$lang" XDG_DATA_HOME="$T/data" "$ROOT/target/debug/ntfy-desktop-native"
    python3 tools/ppm2png.py "$T/$1.ppm" "docs/screenshots/$lang/$1.png"
  }
  shot messages-dark dark
  shot messages-light light
  shot settings dark notifications
done
