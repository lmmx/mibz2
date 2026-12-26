#!/usr/bin/env bash
# prepare.sh: what every arm shares: block lists, inputs, the tracer and the pricing program. Does nothing if it is there.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
mkdir -p "$work/in" "$work/lists" "$work/bin" "$work/build"
[[ -e $work/in/x4.bz2 ]] || { for _ in 1 2 3 4; do cat "$(file wikidata)"; done > "$work/in/x4.tmp" && mv "$work/in/x4.tmp" "$work/in/x4.bz2"; }
[[ -e $work/vg/steps-amd64-linux ]] || "$here/tracer/build.sh" "$work/vg"
if [[ ! -e $work/build/price/release/price ]]; then
    python3 -B "$here/price/make.py" "$work/price-src"
    nice cargo build --quiet --release --offline -j 2 --manifest-path "$work/price-src/Cargo.toml" --target-dir "$work/build/price"
fi
# rows of each block: cfe's `blocks` (index, level, bit, symbols, literals, rows, strips)
for s in wikidata h06 text cargo rustc records random; do
    [[ -e $work/lists/$s.blocks ]] || cp "$top/target/cfe/$s.blocks" "$work/lists/$s.blocks"
    [[ -e $work/lists/$s.bits ]] || awk '{print $3}' "$work/lists/$s.blocks" > "$work/lists/$s.bits"
done
# (three small files have no list: every place where a block may begin)
for s in runs pattern onebyte; do
    [[ -e $work/lists/$s.bits ]] || LC_ALL=C python3 -B "$here/magics.py" "$(file "$s")" > "$work/lists/$s.bits"
done
