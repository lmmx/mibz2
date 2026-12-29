#!/usr/bin/env bash
# Run against a marked executable. Exact same full blocks as the meter.
# Ir/Bc/Bcm only. No synthetic model result can be substituted by these.
set -euo pipefail
here=$(cd "$(dirname "$0")/../compressed-front-end/join/meter" && pwd)
. "$here/env.sh"
arm=$1
s=$2
n=$3
read -ra row < <(sed -n "${n}p" "$work/lists/$s.plan")
[[ ${row[0]} == model && ${row[2]} == 2 && ${row[3]} == 4 ]]
mkdir -p "$results/../profiles/$arm"
d="$results/../profiles/$arm"
o="$work/$arm-$s-$n.cg"
METER=count valgrind -q --tool=callgrind --callgrind-out-file="$o" \
    --combine-dumps=yes --instr-atstart=no --branch-sim=yes --dump-line=no \
    "$work/bin/$arm/run" range "$(file "$s")" "${row[@]:2}" >"$o.log"
grep -q '^counted ' "$o.log"
python3 -B "$here/stages_of.py" "$o" "${row[1]}" >"$d/$s-$n.tsv"
python3 -B "$(dirname "$0")/exclusive.py" "$o" >"$d/$s-$n-functions.tsv"
