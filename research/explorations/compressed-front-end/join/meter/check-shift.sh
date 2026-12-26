#!/usr/bin/env bash
# check-shift.sh ARM: the price of two pairs of Wikidata and two of h06 with the stack moved by 0 to 64 bytes and more, by a filler in the environment.
# The simulators are deterministic: two runs with the stack in one place are the same to the last cycle, so this is the spread of a run.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
arm=$1 tmp=$(mktemp -d "$work/unit.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
export TMPDIR=$tmp
for s in wikidata h06; do
    python3 -B "$here/plan.py" $s "$work/lists" model | sed -n '3p;9p' | while read -r _ key rest; do
        for fill in 0 16 40 2000; do
            FILL=$(printf "%${fill}s") nice "$work/build/price/release/price" "$work/vg" "$tmp/st" "$work/bin/$arm/run" range "$(file $s)" $rest > /dev/null 2>&1 < /dev/null
            tail -n +2 "$tmp/st" | awk -v k="$key" -v f=$fill '$1 < 100 {c += $2} END {printf "%s filler %d: %.1f thousand cycles a block\n", k, f, c / 2000}'
        done
    done
done
