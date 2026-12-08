#!/usr/bin/env bash
# Reproduce the cache model (research/composition-probes/pool-worker-live-set/README.md).
# Needs: valgrind 3.22 (callgrind), corpora/wikidata.bz2 (bench/corpus.sh), Rust 1.99.1.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
cargo build --locked --release --features pooled-division,trace --example pool_live_set
B=target/release/examples/pool_live_set C=corpora/wikidata.bz2 O=${1:-/tmp}
"$B" "$C" pool 1 10 > "$O/ledger.tsv"
run() { tag=$1; shift
  valgrind --tool=callgrind --cache-sim=yes --simulate-wb=yes \
    --D1=32768,8,64 --I1=32768,8,64 --LL=20971520,20,64 \
    --toggle-collect='*probe_decode*' --toggle-collect='*probe_read*' --toggle-collect='*probe_fold*' \
    --callgrind-out-file="$O/cg20.$tag" "$B" "$C" "$@" > /dev/null 2> "$O/cg20.$tag.err"; }
# tag: P (pool order) or S (stream order), workers, h = finished blocks held before the consumer
for a in "P9h0 pool 1 0 9" "P9h1 pool 1 1 9" "P9h5 pool 1 5 9" "P9h10 pool 1 10 9" \
         "P9h14 pool 1 14 9" "P9h18 pool 1 18 9" "P9h30 pool 1 30 9" "P8h8 pool 1 8 8" \
         "P8h10 pool 1 10 8" "S9h1 stream 36 1 9" "S9h10 stream 36 10 9" "S8h10 stream 36 10 8"; do
  run $a
done
