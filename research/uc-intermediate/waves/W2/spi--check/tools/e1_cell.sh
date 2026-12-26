#!/bin/sh
# spi--check: independent E1 rerun of spi-cell-kernel K-iii (pristine copy cellk0/, features unchecked,g32), same
# blocks as the inventor (x1 TRAIN 17 99 76 47). Steady state = (reps3 - reps1)/2 of whole-program totals; stage =
# mode minus the previous mode (iii - pre = cells; pre - setup = prepass).
C=$(cd "$(dirname "$0")/.." && pwd)
S=/tmp/claude-0/s/999598212557/scratchpad/spi-check/cgc
mkdir -p $S $C/out/e1
BIN=$C/cellk0/target/u/release/spi-check-cellk
D=/tmp/claude-0/s/999598212557/scratchpad/uc/data
for LL in 262144,4,64 2097152,16,64; do
  t=$(echo $LL | cut -d, -f1)
  for M in setup pre iii; do
    valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=$LL \
      --cachegrind-out-file=$S/$M.$t.r1.out $BIN $M $D x1 17 99 76 47 --reps 1 > /dev/null 2>&1 &
    valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=$LL \
      --cachegrind-out-file=$S/$M.$t.r3.out $BIN $M $D x1 17 99 76 47 --reps 3 > /dev/null 2>&1 &
    wait
  done
done
python3 - "$S" > $C/out/e1/cell-kiii-steady.json <<'PY'
import json, sys
S = sys.argv[1]
def rd(f):
    ev = None
    for l in open(f):
        if l.startswith('events:'): ev = l.split()[1:]
        if l.startswith('summary:'): return dict(zip(ev, map(int, l.split()[1:])))
out = {}
for t in ('262144', '2097152'):
    st = {}
    for m in ('setup', 'pre', 'iii'):
        a, b = rd(f'{S}/{m}.{t}.r1.out'), rd(f'{S}/{m}.{t}.r3.out')
        st[m] = {k: (b[k] - a[k]) / 2 for k in a}
    out[t] = dict(pre={k: st['pre'][k] - st['setup'][k] for k in st['pre']}, cells={k: st['iii'][k] - st['pre'][k] for k in st['pre']})
print(json.dumps(out))
PY
