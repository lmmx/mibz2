#!/bin/bash
set -eu
cd "$(dirname "$0")"
root=../../..
cargo build --manifest-path "$root/Cargo.toml" --locked --release --features moonshot --lib
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib check.rs -o "$root/target/forest-tests"
"$root/target/forest-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib sparsecheck.rs -o "$root/target/sparse-tests"
"$root/target/sparse-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib dagcheck.rs -o "$root/target/dag-tests"
"$root/target/dag-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib affinecheck.rs -o "$root/target/affine-tests"
"$root/target/affine-tests"
rustc --cfg residue --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib residuecheck.rs -o "$root/target/residue-tests"
"$root/target/residue-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib windowcheck.rs -o "$root/target/window-tests"
"$root/target/window-tests"
rustc --cfg edge --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib edgecheck.rs -o "$root/target/edge-tests"
"$root/target/edge-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib tiercheck.rs -o "$root/target/tier-tests"
"$root/target/tier-tests"
rustc --edition=2021 --cfg moving --cfg spelling -A dead_code -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib movercheck.rs -o "$root/target/move-tests"
"$root/target/move-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib gapcheck.rs -o "$root/target/gap-tests"
"$root/target/gap-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib subsetcheck.rs -o "$root/target/subset-tests"
"$root/target/subset-tests"
rustc --edition=2021 -C opt-level=2 -C debug-assertions=yes -L dependency=$root/target/release/deps --extern mibz2=$root/target/release/libmibz2.rlib fringecheck.rs -o "$root/target/fringe-tests"
"$root/target/fringe-tests"
for x in fold forests ports ray factor feedback grid halo mask overlap edge multiscale moving gapped subsets fringe starts; do
 python3 "$x.py" > "$root/target/$x.txt"
 tail -1 "$root/target/$x.txt"
done
