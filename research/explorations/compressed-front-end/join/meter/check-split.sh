#!/usr/bin/env bash
# check-split.sh ARM: the first two parts of Wikidata counted in one go, against the parts in ../results/ARM/counts.tsv
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
. "$here/env.sh"
arm=$1 tmp=$(mktemp -d "$work/unit.XXXXXX"); trap 'rm -rf "$tmp"' EXIT
end=$(python3 -B "$here/plan.py" wikidata "$work/lists" counts | sed -n 2p | sed 's/^[^-]*-\([0-9]*\) .*/\1/')
METER=count nice valgrind --tool=callgrind --callgrind-out-file="$tmp/cg" --cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --branch-sim=yes --LL=262144,8,64 \
    --instr-atstart=no --combine-dumps=yes --dump-line=no "$work/bin/$arm/run" range "$(file wikidata)" 0 "$end" $(cat "$work/lists/wikidata.bits") > "$tmp/log" 2>&1
python3 -B "$here/stages_of.py" "$tmp/cg" "wikidata/256k/0-$end" > "$tmp/one"
python3 -B - "$tmp/one" "$results/$arm/counts.tsv" <<'PY'
import sys
from collections import defaultdict
def total(lines, keep):
    t = defaultdict(int)
    for x in lines:
        c = x.rstrip("\n").split("\t")
        if keep(c[0]):
            for i, v in enumerate(c[2:]):
                t[i] += int(v)
    return [t[i] for i in range(12)]
one = total(open(sys.argv[1]), lambda k: True)
two = total(open(sys.argv[2]).readlines()[1:], lambda k: k in keys)if (keys := sorted({x.split("\t")[0] for x in open(sys.argv[2]) if x.startswith("wikidata/256k/")}, key=lambda k: int(k.split("/")[2].split("-")[0]))[:2]) else None
names = "Ir Dr Dw I1mr D1mr D1mw DLmr DLmw Bc Bcm Bi Bim".split()
u = lambda v: v[0] / 4 + 14 * (v[9] + v[11]) + v[4] + v[5] + 4 * (v[6] + v[7]) + 8 * v[3]
print("event\tin one go\tparts\tdifference")
for n, a, b in zip(names, one, two):
    print(n, a, b, b - a, sep="\t")
print("U", round(u(one)), round(u(two)), f"{u(two) / u(one) - 1:+.6f}", sep="\t")
PY
