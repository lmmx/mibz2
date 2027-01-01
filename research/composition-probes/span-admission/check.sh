#!/usr/bin/env bash
# Link the differential harness directly against the freshly built candidate.
set -euo pipefail
p=research/composition-probes/span-admission
d="$1/target/release/deps"
bzip=("$d"/libbzip2-*.rlib)
[[ ${#bzip[@]} == 1 ]]
rustc --edition=2021 -C opt-level=2 -C overflow-checks=yes -L "dependency=$d" \
    --extern "mibz2=$d/libmibz2.rlib" --extern "bzip2=${bzip[0]}" \
    "$p/differential.rs" -o "$1/differential"
timeout 300 "$1/differential" 71 120 corpora/wikidata.bz2 \
    research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2
