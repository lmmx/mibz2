#!/usr/bin/env bash
# one.sh TREE RESULTS PAIR..: the model's price of one worker of TREE on pairs of ../sample.json (as wikidata/65+67), by ../meter, as arm A. Results go to
# RESULTS, never to ../results; the shipped tree's and the join's figures for the same pairs are there. one.py makes the table.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd) top=$(cd "$(dirname "$0")/../../../../.." && pwd) m=$(cd "$(dirname "$0")/../meter" && pwd)
export WORK=$top/target/cfe-apart/meter
tree=$1; mkdir -p "$2"; export RESULTS=$(cd "$2" && pwd); shift 2
shared=$top/target/cfe-join-meter
mkdir -p "$WORK/build"
for d in in vg lists build/price; do [[ -e $WORK/$d ]] || ln -s "$shared/$d" "$WORK/$d"; done
"$m/build.sh" A "$tree"
for pair in "$@"; do
    grep -qsF "$pair	" "$RESULTS/A/model.tsv" && continue
    line=$(python3 -B "$m/plan.py" "${pair%%/*}" "$WORK/lists" model | grep -F " $pair ")
    "$m/unit.sh" A $line
done
