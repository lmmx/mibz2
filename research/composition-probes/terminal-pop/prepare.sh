#!/bin/bash
set -euo pipefail
repo=$(git rev-parse --show-toplevel)
d=$(realpath -m "$1")
mkdir -p "$d"/{driver,hole}
git -C "$repo" archive c4c9d7e69441f0af8e40f92f492a43cf1074b561:research/inverse-floor/dec15 |tar -x -C "$d/driver"
git -C "$repo" archive c813435830862f0e54c1d60e603efb6d2aff0bab:research/composition-probes/paired-gap-endpoint overlay.py hole.rs |tar -x -C "$d/hole"
git -C "$repo" diff --exit-code 6fc36e598d4880237ea034b8c90ccd219718fa9b f2651ea66d45014476ac1e5f5ae7d8033314ce00 -- src
python3 "$d/driver/owned.py" "$d/owned"
python3 "$d/driver/native.py" stock "$d/stock"
