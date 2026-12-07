#!/usr/bin/env bash
# Regenerates assets/mdi-subset.ttf: the Material Design Icons (Pictogrammers, Apache-2.0)
# glyphs the app uses, cut out of the full webfont. To add an icon: add its name to ICONS,
# run this script, add the constant to src/icon.rs (the script prints the codepoints).
#
# Needs (all under .tools/, gitignored):
#   cd .tools/mdi && npm pack @mdi/font && tar xzf mdi-font-*.tgz   # creates .tools/mdi/package
#   python3 -m venv .tools/venv && .tools/venv/bin/pip install fonttools
set -euo pipefail
cd "$(dirname "$0")/.."

ICONS=(
  cog-outline          # settings
  broom                # clear messages
  pin-outline          # pin topic
  pin-off-outline      # unpin topic
  bell-off-outline     # muted
  chevron-down         # dropdown, collapse
  chevron-right        # expand
  open-in-new          # external link
  paperclip            # attachment
  magnify              # search
  send-outline         # send
  tune-variant         # send options
  restore              # reset to defaults
  arrow-left           # back
  delete-outline       # delete
  play-outline         # sound preview
  download-outline     # download attachment
)

pkg=.tools/mdi/package
css=$pkg/css/materialdesignicons.css
codes=()
for name in "${ICONS[@]}"; do
  code=$(grep -A1 "^\.mdi-$name::before" "$css" | grep -o 'content: "\\[0-9A-F]*"' | grep -oE "[0-9A-F]{4,5}")
  [ -n "$code" ] || { echo "unknown icon: $name" >&2; exit 1; }
  echo "$name = \\u{$code}"
  codes+=("U+$code")
done

.tools/venv/bin/pyftsubset "$pkg/fonts/materialdesignicons-webfont.ttf" \
  --unicodes="$(IFS=,; echo "${codes[*]}")" \
  --output-file=assets/mdi-subset.ttf --no-hinting --desubroutinize
ls -l assets/mdi-subset.ttf
