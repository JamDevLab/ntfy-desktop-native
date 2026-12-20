#!/bin/sh
# Regenerates assets/icon-*.png and assets/icon.ico from docs/icon.svg, assets/tray-white-32.png from docs/tray-icon.svg (needs rsvg-convert and python3).
set -e
cd "$(dirname "$0")/.."
for s in 16 32 48 64 256; do
  rsvg-convert -w "$s" -h "$s" docs/icon.svg -o "assets/icon-$s.png"
done
rsvg-convert -w 32 -h 32 docs/tray-icon.svg -o assets/tray-white-32.png
# PNG-in-ICO (valid since Windows Vista): 6 byte header, 16 byte entry per image, then the PNGs.
python3 - <<'PY'
import struct
sizes = [16, 32, 48, 256]
pngs = [open(f"assets/icon-{s}.png", "rb").read() for s in sizes]
out = struct.pack("<HHH", 0, 1, len(sizes))
offset = 6 + 16 * len(sizes)
for s, p in zip(sizes, pngs):
    out += struct.pack("<BBBBHHII", s % 256, s % 256, 0, 0, 1, 32, len(p), offset)
    offset += len(p)
open("assets/icon.ico", "wb").write(out + b"".join(pngs))
PY
