#!/usr/bin/env bash
# Reproduce the walk-footprint cache model (research/composition-probes/pool-walk-footprint/README.md).
# Needs: valgrind 3.22 (callgrind), corpora/wikidata.bz2 (bench/corpus.sh; needs lbzip2), Rust 1.99.1.
# Applies probe.patch (branch-only instrumentation of src/open/lanes.rs) in a scratch worktree.
set -euo pipefail
top=$(git rev-parse --show-toplevel); here=$top/research/composition-probes/pool-walk-footprint
O=${1:-/tmp/pool-walk-footprint}; mkdir -p "$O"; W=$O/wt
git -C "$top" worktree add --detach "$W" 538fa806c2f8fd6d66ad40a60c66b8297278ab36
git -C "$W" apply "$here/probe.patch"
(cd "$W" && cargo build --locked --release --features pooled-division,trace --example pool_live_set)
B=$W/target/release/examples/pool_live_set C=$top/corpora/wikidata.bz2
run() { tag=$1 ll=$2 g=$3; shift 3
  MIBZ2_WALK_GATHER=$g valgrind --tool=callgrind --cache-sim=yes --simulate-wb=yes \
    --D1=32768,8,64 --I1=32768,8,64 --LL="$ll" \
    --toggle-collect='*probe_decode*' --toggle-collect='*probe_read*' --toggle-collect='*probe_fold*' \
    --callgrind-out-file="$O/cg.$tag" "$B" "$C" "$@" > /dev/null 2> "$O/$tag.err"
  grep -q 'fold 2bd244e7f48c309e' "$O/$tag.err"; }   # every arm's fold equals bzip2 -d's
# per-worker share of a 20 MB L3 (one worker, nothing held): Q<share in 100 kB>
for a in "Q20 20971520,20,64" "Q5 5242880,20,64" "Q29 2883584,11,64" "Q24 2359296,9,64" \
         "Q21 2097152,8,64" "Q18 1835008,7,64" "Q16 1572864,6,64" "Q13 1310720,5,64" "Q10 1048576,4,64"; do
  set -- $a; run "$1" "$2" 0 pool 1 0 1
  case $1 in Q20|Q5) ;; *) run "G$1" "$2" 1 pool 1 0 1 ;; esac
done
# the existing round-robin model (pool-worker-live-set's): workers dealt blocks, h blocks held
run P4h3 20971520,20,64 0 pool 1 3 4; run P7h8 20971520,20,64 0 pool 1 8 7
run P9h10 20971520,20,64 0 pool 1 10 9; run GP9h10 20971520,20,64 1 pool 1 10 9
run S9h10 20971520,20,64 0 stream 36 10 9
run L2 262144,4,64 0 pool 1 0 1          # LL set to the i9's 256 KiB L2: which loads leave L2
MIBZ2_WALK_CENSUS=1 "$B" "$C" pool 1 0 1 2>&1 >/dev/null | grep walkcensus > "$O/walk_census.tsv"
python3 "$here/phases.py" "$O"/cg.* > "$O/phases.tsv"
