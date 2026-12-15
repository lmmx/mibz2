#!/bin/bash
# Run from this directory. Use a new, disposable output path, e.g. /tmp/replay/split.
set -euo pipefail
d=$(realpath -m "$1")
mkdir -p "$d/driver"
pin=c4c9d7e69441f0af8e40f92f492a43cf1074b561
git -C "$(git rev-parse --show-toplevel)" archive "$pin:research/inverse-floor/dec15" | tar -x -C "$d/driver"
python3 "$d/driver/owned.py" "$d/owned"
python3 "$d/driver/native.py" stock "$d/stock"
