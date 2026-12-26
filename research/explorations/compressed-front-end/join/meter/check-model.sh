#!/usr/bin/env bash
# check-model.sh ARM: the tracer against lackey and the pricing copy against `sim`, on one block of Wikidata after a tiny one.
# The stack stands where the environment ends, and the library's copies take other steps on other alignments: if a few steps differ and
# the shifts are no multiples of 64, run it again with FILL=N, N more bytes in lackey's environment, to bring the two together.
# Needs ../../sim built into target/cfe-sim. Lackey takes a minute or two.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
arm=$1 sim=$top/target/cfe-sim/release tmp=$(mktemp -d "$work/unit.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
export TMPDIR=$tmp
bits=$(sed -n 5,6p "$work/lists/wikidata.bits")
KEEP=$tmp/steps.t nice "$work/build/price/release/price" "$work/vg" "$tmp/stages" "$work/bin/$arm/run" range "$(file wikidata)" 1 2 $bits 2> /dev/null
F=$(printf "%${FILL:-0}s") METER=trace VALGRIND_OPTS=--vex-guest-chase=no nice "$sim/trace" "$tmp/lackey.t" "$work/bin/$arm/run" range "$(file wikidata)" 1 2 $bits
python3 -B "$here/diff-trace.py" "$tmp/lackey.t" "$tmp/steps.t"
nice "$sim/sim" "$tmp/steps.t" | awk '$1 ~ /^[0-9]+$/ {print $1, $2, $3, $4, $6, $7, $8}' > "$tmp/a"
tail -n +2 "$tmp/stages" | awk '{print $1, $2, $3, $4, $5, $6, $7}' > "$tmp/b"
cmp "$tmp/a" "$tmp/b" && echo "prices the same by sim and by price: $(wc -l < "$tmp/a") stages"
