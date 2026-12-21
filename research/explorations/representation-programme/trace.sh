#!/usr/bin/env bash
# Run from the repository root. First argument is the pinned Wikidata corpus.
set -euo pipefail
p=research/explorations/representation-programme
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf '%s  %s\n' 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 "$1" | sha256sum -c - >&2
bash "$p/stage.sh" "$tmp/tree"
sed -i '/blocks.push(block);/i\        census(id, \&block, \&psi, 32);' "$tmp/tree/src/programme.rs"
cat "$p/trace.rs" >> "$tmp/tree/src/programme.rs"
export CARGO_TARGET_DIR="$tmp/target"
cargo build --release --locked --manifest-path "$tmp/tree/Cargo.toml" --bin constructor --features par-fused,worker-kernel-stack,retained-ranks
printf 'block\tlanes\tarm\tn\tr\tprobes\tl1_miss\tl2_miss\tllc_miss\tskips\tpair_l1\tpair_l2\tpair_llc\n'
"$tmp/target/release/constructor" "$1" research/cost-map/results/block-costs.tsv check
