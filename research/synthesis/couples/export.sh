#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/couples"
w=${1:?absolute scratch path}
data=${2:?fixtures}
mkdir -p "$w/g"
rev=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" src research/inverse-floor | tar -xC "$w"
cd "$w"
python3 "$d/../rendezvous/adapt.py"
f=src/open/pages.rs
sed -i -e '/pub(crate) struct Pages {/a\    key:u32,' -e '/self.ready = true;/a\        self.key=b.crc;' -e '/k.backward_induction(/a\        self.export(k,n,p);' "$f"
cat "$d/dump.rs" >> "$f"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1 -C target-cpu=skylake)
rustc "${flags[@]}" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o "libexport.rlib"
rustc "${flags[@]}" "$d/../diagonal/bench.rs" --extern mibz2="libexport.rlib" -o export
./export "$data/wiki.bz2" verify emitted
cmp emitted "$data/gold"
test "$(ls g/*.bands|wc -l)" = 233
