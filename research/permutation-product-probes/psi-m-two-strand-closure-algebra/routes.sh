#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/permutation-product-probes/psi-m-two-strand-closure-algebra
rev=610c183906316c6a91ebaf161859529d5e492fcb
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum --quiet -c -
mkdir -p target
t=$(mktemp -d "$PWD/target/strand-count.XXXXXXXX")
echo "$t"
git archive "$rev" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
touch "$t/probe-export"
python3 -B "$d/prepare.py" "$t" "${CHUNKS:-target/distinct-chunks}" > "$t/manifest"
export CARGO_TARGET_DIR="$t/build" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
(cd "$t"; cargo +1.99.1 build --locked --release --example cut --example strand_route)
# Keep every complete span. No attempt to start a new stream at a chunk seam.
"$t/build/release/examples/cut" "$t/prefix" "$t/prefix.bz2" 9999999 >> "$t/manifest"
(cd "$t"; sha256sum prefix prefix.bz2 >> manifest)
"$t/build/release/examples/strand_route" corpora/wikidata.bz2 > "$t/wd.route"
"$t/build/release/examples/strand_route" "$t/prefix.bz2" > "$t/prefix.route"
wc -l "$t/"*.route
