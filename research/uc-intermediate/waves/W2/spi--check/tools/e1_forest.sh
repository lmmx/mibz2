#!/bin/sh
# spi--check: independent E1 rerun of the spi-forest-kernel constructor (merge3 + dfs2), pristine source copy fk0/
# (sha256 in out/source-pins.txt), fresh target dirs under spi--check/fk0/target. Same blocks as the inventor
# (x1 TRAIN 0 37 73 90; distinct DEV 700) plus a second, larger-r TRAIN set (13 61 100 110) to test block-choice bias.
# Geometry: I1/D1 32 KiB 8-way 64 B; LL = 256 KiB 4-way (i9 L2) and 2 MiB 16-way (ten-worker L3 share).
# Raw Cachegrind files stay in the scratchpad (regenerable); per-function JSON goes to out/e1/.
set -e
C=$(cd "$(dirname "$0")/.." && pwd)
S=/tmp/claude-0/s/999598212557/scratchpad/spi-check/cg
mkdir -p $S $C/out/e1
K=$C/fk0/target/release/spi-check-fk
KU=$C/fk0/target/unchecked/release/spi-check-fk
cg() {  # tag LL bin sset "ids" [mode] [rep]
  mode=${6:-full2}; rep=${7:-1}
  valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=$2 \
    --cachegrind-out-file=$S/$1.out $3 $mode $4 , 1 1 $rep $5 > $C/out/e1/$1.stdout 2> $S/$1.log
  python3 $C/tools/cg_parse.py $S/$1.out > $C/out/e1/$1.json
}
for LL in 262144,4,64 2097152,16,64; do
  t=$(echo $LL | cut -d, -f1)
  cg unc.$t.trainA $LL $KU x1 "0 37 73 90" & cg chk.$t.trainA $LL $K x1 "0 37 73 90" & wait
  cg unc.$t.trainB $LL $KU x1 "13 61 100 110" & cg unc.$t.dev $LL $KU distinct "700" & wait
done
# ROI isolation: merge-only mode (dfs2 must not appear) and repetition (steady state vs first touch), LL = L2
cg unc.262144.trainA.merge2 262144,4,64 $KU x1 "0 37 73 90" merge2 1 &
cg unc.262144.trainA.rep2 262144,4,64 $KU x1 "0 37 73 90" full2 2 & wait
# line-level split of dfs2 (chain loop vs cell loop), unchecked, LL = L2
python3 $C/tools/cg_parse.py $S/unc.262144.trainA.out --lines dfs2 > $C/out/e1/unc.262144.trainA.dfs2-lines.json
python3 $C/tools/cg_parse.py $S/unc.2097152.trainA.out --lines dfs2 > $C/out/e1/unc.2097152.trainA.dfs2-lines.json
echo done
# --- second stage (added after the first ledger showed block-choice sensitivity: trainA mean r 76.7K, trainB 56.1K,
# TRAIN mean 65.2K): 24 TRAIN blocks (ord 0,5,...,115) and 3 DEV blocks with the line-split build fk/ (same measured
# functions; atc! only separates the chain-path load's line), both LL sizes; checked fk build at LL = L2.
KS=$C/fk/target/unchecked/release/spi-check-fk
KSC=$C/fk/target/release/spi-check-fk
T24=$(seq 0 5 115 | tr '\n' ' ')
cg split24.262144 262144,4,64 $KS x1 "$T24" & cg split24.2097152 2097152,16,64 $KS x1 "$T24" & wait
cg split24chk.262144 262144,4,64 $KSC x1 "$T24" & cg splitdev.262144 262144,4,64 $KS distinct "0 700 1500" & wait
cg splitdev.2097152 2097152,16,64 $KS distinct "0 700 1500"
for t in split24.262144 split24.2097152 split24chk.262144 splitdev.262144 splitdev.2097152; do
  python3 $C/tools/cg_parse.py $S/$t.out --lines dfs2 > $C/out/e1/$t.dfs2-lines.json
done
echo done2
