#!/bin/bash
# The stage's price on the simulator, in cycles. The WARM (3) full blocks before are run too, under other marks, so that its caches and predictors are warm.
# price.sh                      Wikidata's blocks 71, 73 and 75: shipped, one lane, two, three
# price.sh FROM TO [FILE]       the blocks FROM to TO of a file (Wikidata) by several rules of pairing: a full block's mean (3,200 symbols and more)
# ROWS : which of these rules, see below. (The tracer stops at 60 million instructions: with blocks of 900,000 symbols, WARM=1 and two blocks.)
# TABLES=plain : the slow table builder, and not the fast one of `../tables`; SIM : more arguments for `sim`, as jcc=1
set -e
here=$(cd "$(dirname "$0")" && pwd); root=$(cd "$here/../../../.." && pwd)
sim=$root/target/cfe-sim/release; out=${CARGO_TARGET_DIR:-$root/target/cfe-lanes}; file=${3:-$root/corpora/wikidata.bz2}
export VALGRIND_OPTS=--vex-guest-chase=no
if [ "$TABLES" = plain ]; then dir=$here; export CARGO_TARGET_DIR=$out; else dir=$here/with-tables; export CARGO_TARGET_DIR=$out/whole; fi
(cd "$dir" && cargo build --release --offline -j 2 2>/dev/null)
bin=$CARGO_TARGET_DIR/release; t=$out/t; mkdir -p "$t"
# row NAME BLOCKS LANES LEVEL BITS... : cycles a block of the regions (thousands), and the loop's slots and mispredicts
row() {
  local at=$t/$$-$1; VALGRIND_OPTS=$VALGRIND_OPTS "$sim/trace" "$at" "$bin/price" "$3" "$file" "$4" "$warm" "${@:5}" >/dev/null 2>"$at.err" || { cat "$at.err"; return 1; }
  # shellcheck disable=SC2086
  "$sim/sim" "$at" $SIM | awk -v n="$2" -v name="$1" '$1 == 1 { h = $2 } $1 == 7 { b = $2 } $1 == 6 { l = $2; s = $4; m = $6 }
    END { n *= 1000; printf "%-26s loop %7.1f  header %6.1f  tables %5.1f  stage %7.1f | loop: %7.1f slots, %5.2f mispredicts\n", name, l/n, h/n, b/n, (l+h+b)/n, s/n, m/n }'
  rm "$at" "$at.err"
}
list=$t/$$-list; "$bin/check" list "$file" > "$list"; trap 'rm -f "$list"' EXIT
bits() { awk -v a="$1" -v b="$2" -v least="$3" '$1 >= a && $1 <= b && $5 >= least { print $3 }' "$list"; }
level=$(awk -v a="${1:-71}" '$1 == a { print $2 }' "$list")
before=$(bits 0 $((${1:-71} - 1)) 3200 | tail -${WARM:-3}); warm=$(echo "$before" | wc -w)
if [ $# = 0 ]; then
  a=$(bits 71 71 0); b=$(bits 73 73 0); c=$(bits 75 75 0)
  row "shipped, 73" 1 0 "$level" $before "$b"
  row "one lane, 73" 1 1 "$level" $before "$b"
  row "two lanes, 73 and 75" 2 2 "$level" $before "$b" "$c"
  row "three lanes, 71, 73, 75" 3 3 "$level" $before "$a" "$b" "$c"
  exit
fi
all=$(bits "$1" "$2" 0); full=$(bits "$1" "$2" 3200); n=$(echo "$full" | wc -w)
echo "blocks $1 to $2: $(echo "$all" | wc -w), $n of them full"
[ "$n" -gt 0 ] || exit 1
for r in ${ROWS:-shipped one neighbours next refilled next3 refilled3}; do
  case $r in
    shipped) row "shipped" "$n" 0 "$level" $before $all ;;
    one) row "one lane" "$n" 1 "$level" $before $all ;;
    neighbours) row "two, neighbours" "$n" 2x2 "$level" $before $all ;;
    next) row "two, next full" "$n" 2x2 "$level" $before $full ;;
    refilled) row "two, refilled" "$n" 2 "$level" $before $all ;;
    next3) row "three, next full" "$n" 3x3 "$level" $before $full ;;
    refilled3) row "three, refilled" "$n" 3 "$level" $before $all ;;
  esac
done
