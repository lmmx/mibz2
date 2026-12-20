#!/usr/bin/env bash
# Run from the repository root, with the pinned search commit fetched.
set -euo pipefail
d=research/explorations/bounded-inversion
s=7271eb73d0847b17bae19adabd93345d6aa18ff1:research/explorations/decoder-counterexample-search
test "$(sha256sum "$1" | cut -d' ' -f1)" = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
work=$(mktemp -d "$PWD/../inversion.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/src"
git show "$s/census/Cargo.toml" | sed "s@^mibz2 = .*@mibz2 = { path = \"$PWD\" }@" > "$work/Cargo.toml"
git show "$s/census/src/main.rs" |
    sed "/let (lz_l, lz_c, lz_cb) = lz32k_stats/r $d/observe.rs" > "$work/src/main.rs"
cargo run --quiet --release --offline --manifest-path "$work/Cargo.toml" -- \
    "$1" research/cost-map/results/block-costs.tsv "$work/search.tsv" "$work/search.json" > "$work/log"
diff -u <(git show "$s/results/wikidata-233-census.tsv") "$work/search.tsv"
diff -u <(git show "$s/results/wikidata-233-summary.json") "$work/search.json"
echo -e 'block\tn\tr\tsigma\torbit\tborder\tliterals\tcopies\tmaxW\tfresh\treg16\tmiss32K\tmiss256K\tmiss2M'
grep '^ROW' "$work/log" | cut -f2-
