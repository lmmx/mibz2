#!/usr/bin/env bash
# After build.sh, check all Open-admitted Wikidata members for late errors.
set -euo pipefail
dir=$(cd "$(dirname "$0")" && pwd)
out=$(cd "$1" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cp corpora/wikidata.bz2 "$tmp/w.bz2"
cd "$tmp"
bzip2recover w.bz2 >"$out/recovery.log" 2>&1
for a in control candidate; do
    rustc --edition=2021 -O "$dir/blocks.rs" \
        --extern "mibz2=$out/$a/release/libmibz2.rlib" -o "$out/blocks-$a"
    "$out/blocks-$a" > "$out/blocks-$a.tsv"
done
cmp "$out/blocks-control.tsv" "$out/blocks-candidate.tsv"
wc -l "$out/blocks-control.tsv"
sha256sum "$out/blocks-control.tsv"
