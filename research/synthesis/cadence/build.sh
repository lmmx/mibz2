#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/cadence"
w=${1:?scratch}
mkdir -p "$w"
rev=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" archive "$rev" src research/inverse-floor | tar -xC "$w"
cd "$w"
rustc -O --edition=2021 -C overflow-checks=true "$d/proof.rs" -o proof
./proof
python3 "$d/../replication/adapt.py" seams
cat "$d/supply.rs" >>src/open.rs
cat "$d/capture.rs" >>src/open/tour.rs
echo 'pub use open::{Snapshots,Sheet};' >>src/lib.rs
echo 'pub fn finish_lap(v:&mut Vec<u8>,r:&mut Vec<(u32,u8,u8)>,s:&mut Vec<u8>,k:Kernels)->Result<u32,ErrorKind>{ rle::unrle_in_place(v,r,s,k) }' >>src/lib.rs
rustc --edition 2021 -O -Aunused -Aprivate_interfaces --crate-type rlib --crate-name mibz2 src/lib.rs -o libmibz2.rlib
cp research/inverse-floor/{tape.rs,cursor.rs,lap.rs} .
cp "$d"/{bench.rs,ribbon.rs,schedule.rs,loan.rs} .
rustc --edition 2021 -O -C target-cpu=skylake --extern mibz2=libmibz2.rlib bench.rs -o bench
