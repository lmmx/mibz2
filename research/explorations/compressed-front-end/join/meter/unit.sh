#!/usr/bin/env bash
# unit.sh ARM KIND KEY ARGUMENTS...: one piece of work of plan.py. Its rows are added to results/ARM/KIND.tsv in one go, or not at all.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
arm=$1 kind=$2 key=$3; shift 3
out=$results/$arm/$kind.tsv bin=$work/bin/$arm
tmp=$(mktemp -d "$work/unit.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
export TMPDIR=$tmp
set_=${key%%/*} input=$(file "${key%%/*}")
case $kind in
    counts) # The settings of strip-constructor-lb64-i9/lab/count.sh; the second pass has a last level of 2 MiB, 16 ways
        case $key in */256k/*) ll="--branch-sim=yes --LL=262144,8,64" ;; *) ll="--branch-sim=no --LL=2097152,16,64" ;; esac
        METER=count nice valgrind --tool=callgrind --callgrind-out-file="$tmp/cg" --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 $ll \
            --instr-atstart=no --combine-dumps=yes --dump-line=no "$bin/run" range "$input" "$@" > "$tmp/log" 2>&1 || { cat "$tmp/log" >&2; exit 1; }
        grep -q "^counted " "$tmp/log"
        python3 -B "$here/stages_of.py" "$tmp/cg" "$key" > "$tmp/rows"
        head="set/cache/blocks\tstage\tIr\tDr\tDw\tI1mr\tD1mr\tD1mw\tDLmr\tDLmw\tBc\tBcm\tBi\tBim" ;;
    model) # Two blocks after two as warm-up, in the arm's own order
        nice "$work/build/price/release/price" "$work/vg" "$tmp/stages" "$bin/run" range "$input" "$@" > "$tmp/log" 2>&1 || { cat "$tmp/log" >&2; exit 1; }
        # forms the price list lacks are priced as one slot; new ones in an arm must be looked at
        { grep "^no measured form" "$tmp/log" || true; } | sed 's/^[^:]*: //; s/; /\n/g' | flock "$work/lock" sort -u -o "$results/$arm/unmeasured.txt" - $(ls "$results/$arm/unmeasured.txt" 2> /dev/null || true)
        tail -n +2 "$tmp/stages" | sed "s|^|$key\t|" > "$tmp/rows"
        head="set/pair\t$(head -1 "$tmp/stages")" ;;
    bytes)
        nice "$bin/bytes" "$1" "$input" "$2" > "$tmp/one"
        sed "s|^|$key\t|" "$tmp/one" > "$tmp/rows"
        head="set/route/workers/run\tpeak_live\tpeak_live_small\tallocated\tallocated_small\tallocations\tpeak_resident_over_input\toutput" ;;
esac
[[ -s $tmp/rows ]]
exec 9> "$work/lock"; flock 9
[[ -e $out ]] || echo -e "$head" > "$out"
grep -qF "$key	" "$out" && { echo "$arm $kind $key was there already" >&2; exit 0; }
cat "$tmp/rows" >> "$out"
echo "$arm $kind $key"
