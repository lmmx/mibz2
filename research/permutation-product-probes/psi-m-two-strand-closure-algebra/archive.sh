#!/usr/bin/env bash
# Optional reproduction of the *original* input bug, with its original source.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/permutation-product-probes/psi-m-two-strand-closure-algebra
rev=0a977df9b5c6e617f80e45587b33939903bf2480
mkdir -p target
t=$(mktemp -d "$PWD/target/strand-archive.XXXXXXXX")
echo "$t"
git archive "$rev" Cargo.lock Cargo.toml src "$d" tests examples benches | tar -x -C "$t"
cargo +1.99.1 build --release --locked --target-dir "$t/build" --manifest-path "$t/$d/Cargo.toml"
exe="$t/build/release/psi-m-two-strand-closure-algebra"
"$exe" wikidata corpora/wikidata.bz2 research/cost-map/results/block-costs.tsv > "$t/wd"
cmp "$t/wd" "$d/results-wikidata.txt"
export MAX_BLOCKS=500
p=${CHUNKS:-target/distinct-chunks}
"$exe" distinct "$p/c00.bin" "$p/c01.bin" > "$t/both"
"$exe" distinct "$p/c00.bin" > "$t/first"
cmp "$t/both" "$d/results-distinct.txt"
cmp "$t/first" "$t/both"
echo 'The original two-argument answer is identical to c00 alone.'
