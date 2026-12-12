#!/usr/bin/env bash
# After build.py. Reuse the original corpus and mutations with the new library.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
base=target/tour-release
old=research/composition-probes/sentinel-tour-paid
test -s "$base/libpaired.rlib"
rustc --edition=2021 -O --crate-type=rlib --crate-name=mibz2 src/lib.rs -o "$base/libstock.rlib"
cp "$old/guard.rs" "$base/"
sed 's@p.parents\[2\] / "target" / "sentinel-tour"@p@' "$old/guards.py" > "$base/guards.py"
python3 -B "$base/guards.py" corpora/wikidata.bz2
