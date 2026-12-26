#!/bin/sh
# usage: price.sh NAME CORPUS BLOCK BLOCK [-- sim options]: plan and finish both blocks with the decoder of that name (build.sh) and
# price the second by stage. Marks: 1 header and tables, 6 lookups, 2 front, 8 Open's question, 9 fill, 10 walk, 3 the rest of the
# plan, 4 finish; the first block's are 100 more. SKIP: marks left out of the trace, which may have 60 million instructions (default: the first
# block's symbols and walk).
top=$(cd "$(dirname "$0")/../../../../.." && pwd); t=$top/target/cfe-ordinary
name=$1; corpus=$2; a=$3; b=$4; shift 4; [ $# -gt 0 ] && shift
file=$top/corpora/other/$corpus.bz2; [ "$corpus" = wikidata ] && file=$top/corpora/wikidata.bz2
bit() { awk -v i="$1" '$1 == i { print $3 }' "$t/blocks/$corpus.blocks"; }
mkdir -p "$t/traces"; out=$t/traces/whole-$name-$corpus-$b
CFE_SKIP=${SKIP-101,106,110} VALGRIND_OPTS=--vex-guest-chase=no "$top/target/cfe-sim/release/trace" "$out" "$t/bin/$name-cfe" "$file" 9 2 1 "$(bit "$a")" "$(bit "$b")" 2>&1 | grep -v "^[0-9]* bytes"
echo "== $name $corpus $b"
"$top/target/cfe-sim/release/sim" "$out"
for o in "$@"; do echo "-- $o"; "$top/target/cfe-sim/release/sim" "$out" "$o"; done
rm -f "$out"
