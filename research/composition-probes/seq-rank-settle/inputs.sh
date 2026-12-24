#!/bin/bash
# From repository root, with the bench-data branch available at the exact pin.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
dest=$1
mkdir -p "$dest"
dest=$(cd "$dest" && pwd)
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows prefix | tar xf - -C "$dest"
cargo build --release --locked --example windows --example cut
python3 bench/wikidata.py build bench/wikidata.json "$dest/windows/wikidata-20261019" \
    "$PWD/target/release/examples/windows" "$dest/wikidata.bz2"
python3 bench/wikidata_distinct.py build bench/wikidata-distinct.json "$dest/prefix/wikidata-20261214" \
    "$PWD/target/release/examples/cut" "$dest/distinct.bz2"
cp research/pooled-division/corpora/{records,random}.bz2 \
    research/composition-probes/forward-slot4-parity-rescue-i9/corpora/{pattern,runs,text}.bz2 \
    research/composition-probes/middle-workers-open/onebyte.bz2 "$dest/"
(cd "$dest" && sha256sum -c "$here/results/inputs.sha256")
