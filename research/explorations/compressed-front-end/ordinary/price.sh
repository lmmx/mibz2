#!/bin/sh
# usage: price.sh WHAT CORPUS INDEX... [-- sim options]: one stage alone by the simulator (see src/bin/price.rs)
top=$(cd "$(dirname "$0")/../../../.." && pwd); t=$top/target/cfe-ordinary; b=${BUILD:-$t/build}/release
what=$1; corpus=$2; shift 2; blocks=
while [ $# -gt 0 ] && [ "$1" != -- ]; do blocks="$blocks $1"; shift; done
[ $# -gt 0 ] && shift
file=$top/corpora/other/$corpus.bz2; [ "$corpus" = wikidata ] && file=$top/corpora/wikidata.bz2
mkdir -p "$t/traces"; out=$t/traces/$what-$corpus-$$
VALGRIND_OPTS=--vex-guest-chase=no "$top/target/cfe-sim/release/trace" "$out" "${PRICE:-$b/price}" "$what" "$file" "$t/blocks/$corpus.blocks" $blocks >/dev/null 2>&1
"$top/target/cfe-sim/release/sim" "$out"
for o in "$@"; do echo "-- $o"; "$top/target/cfe-sim/release/sim" "$out" "$o"; done
rm -f "$out"
