#!/bin/sh
# usage: price.sh WHAT CORPUS INDEX... [-- sim options] | price.sh WHAT made WIDTHS [-- sim options]: one stage alone by the simulator (see
# src/bin/price.rs). PRICE: another build of that program.
top=$(cd "$(dirname "$0")/../../../.." && pwd); t=$top/target/cfe-ordinary; b=${BUILD:-$t/build}/release
what=$1; corpus=$2; shift 2; blocks=
while [ $# -gt 0 ] && [ "$1" != -- ]; do blocks="$blocks $1"; shift; done
[ $# -gt 0 ] && shift
file=$top/corpora/other/$corpus.bz2; list=$t/blocks/$corpus.blocks; [ "$corpus" = wikidata ] && file=$top/corpora/wikidata.bz2
[ "$corpus" = made ] && { file=made; list=; }
mkdir -p "$t/traces"; out=$t/traces/$what-$corpus-$$
echo "== $what $corpus$blocks"
VALGRIND_OPTS=--vex-guest-chase=no "$top/target/cfe-sim/release/trace" "$out" "${PRICE:-$b/price}" "$what" "$file" $list $blocks 2>&1 | grep "records\|runs in"
"$top/target/cfe-sim/release/sim" "$out"
for o in "$@"; do echo "-- $o"; "$top/target/cfe-sim/release/sim" "$out" "$o"; done
rm -f "$out"
