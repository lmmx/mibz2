#!/bin/bash
# Optional search. The committed proofs have independent, cheaper checkers.
set -euo pipefail
cd "$(dirname "$0")"
export OPENBLAS_NUM_THREADS=1
d=../../target/cnf
mkdir -p "$d"
test -e ../../target/floor/attributes.bin || ./attributes.sh
./minor.sh
./paths.sh
./greedy.sh
./bargain.sh
python3 bargain.py 0 16 "$d"/mark16 60 500
python3 integral.py 0 16 "$d"/mark16
python3 forkproof.py "$d"/mark16
python3 onebit.py "$d"/mark16 "$d"/one16
python3 treeproof.py "$d"/one16 48 0 4 "$d"/one16.tree
python3 slotsfit.py "$d"/one16.ub "$d"/one16
# Repack from these search outputs without replacing a saved proof.
python3 - "$d" <<'PY'
import sys,keycheck,bitcheck
d=sys.argv[1]
keycheck.normalize(d+'/mark16',d+'/proof16')
bitcheck.encode(d+'/one16',d+'/binary16')
u,a=keycheck.load(0)
keycheck.check(d+'/proof16',u,a,16)
bitcheck.replay(d+'/binary16',u,a,16)
PY
for pair in '0 11 011' '3 16 316';do
    read -r layout time id <<< "$pair"
    ../../target/greedy ../../target/floor/attributes.bin "$layout" "$time" >"$d/g$id.ub"
    python3 bargain.py "$layout" "$time" "$d/m$id" 40 1500
done
