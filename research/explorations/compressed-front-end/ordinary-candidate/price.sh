#!/bin/sh
# usage: price.sh WORK NAME CORPUS BLOCK BLOCK [-- sim options]: plan and finish both blocks with WORK/bin/NAME-cfe and price the second by stage
# (`tests/marks.py` has the marks). As `../ordinary/decoder/price.sh`, in a directory of its own. SKIP: marks left out of the trace, which may
# have 60 million instructions (default: the first block's symbols and walk). WORK/bin/NAME-cfe: `make.py --marks TO`, then
# `cargo build --release --example cfe` in TO; for the shipped decoder, `../ordinary/decoder/build.sh base`.
top=${TOP:-$(cd "$(dirname "$0")/../../../.." && pwd)}; t=$top/target/cfe-ordinary
work=$1; name=$2; corpus=$3; a=$4; b=$5; shift 5; [ $# -gt 0 ] && shift
file=$top/corpora/other/$corpus.bz2; [ "$corpus" = wikidata ] && file=$top/corpora/wikidata.bz2
bit() { awk -v i="$1" '$1 == i { print $3 }' "$t/blocks/$corpus.blocks"; }
mkdir -p "$work/traces"; out=$work/traces/$name-$corpus-$b
CFE_SKIP=${SKIP-101,106,110} VALGRIND_OPTS=--vex-guest-chase=no "$top/target/cfe-sim/release/trace" "$out" "$work/bin/$name-cfe" "$file" 9 2 1 "$(bit "$a")" "$(bit "$b")" 2>&1 | grep -v "^[0-9]* bytes"
echo "== $name $corpus $b"
"$top/target/cfe-sim/release/sim" "$out"
for o in "$@"; do echo "-- $o"; "$top/target/cfe-sim/release/sim" "$out" "$o"; done
rm -f "$out"
