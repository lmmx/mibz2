#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
rustc --edition 2021 -O -C target-cpu=skylake -A dead_code --extern mibz2="$d/floor/libmibz2.rlib" writeprice.rs -o "$d/writeprice"
"$d/writeprice" ../../corpora/wikidata.bz2 "$d/floor/first.pack"
"$d/writeprice" "$d/floor/pivot.bz2" "$d/floor/next.pack"
sha256sum "$d/floor/"{first,next}.pack >writeprice.log
