#!/bin/sh
# E1: Cachegrind at i9 geometry (I1/D1 32 KiB 8-way; LL = 256 KiB 4-way = L2, and LL = 2 MiB 16-way = ten-worker
# L3 share) on 4 TRAIN blocks and 1 DEV distinct block, checked and unchecked builds.  2 processes at a time.
cd "$(dirname "$0")"
mkdir -p cg
K=kernel/target/release/spi-forest-kernel
KU=kernel/target/unchecked/release/spi-forest-kernel
TR="0 37 73 90"; DV="700"
cg() {  # tag ll bin sset ids
  valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=$2 \
    --cachegrind-out-file=cg/$1 $3 full2 $4 , 1 1 1 $5 > cg/$1.stdout 2> cg/$1.log
  python3 cgsum.py cg/$1 > cg/$1.json
}
for LL in 262144,4,64 2097152,16,64; do
  t=$(echo $LL | cut -d, -f1)
  cg chk.$t.train $LL $K x1 "$TR" & cg unc.$t.train $LL $KU x1 "$TR" & wait
  cg chk.$t.dev $LL $K distinct "$DV" & cg unc.$t.dev $LL $KU distinct "$DV" & wait
done
# line-level mispredict / miss profile of the measured functions (unchecked, LL = L2), kept as a small text file
cg_annotate --show=Bcm,Ir,D1mr,DLmr --threshold=0 cg/unc.262144.train 2>/dev/null | python3 linetop.py > out/e1-lines-train-unc.txt
# per-function totals and block counters kept in out/; the raw cachegrind files are deleted (regenerable)
for f in cg/*.json cg/*.stdout; do cp $f out/e1-$(basename $f); done
# v1 serial vs 8 interleaved lanes / 32 root chunks, block 0, LL = L2
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
  --cachegrind-out-file=cg/v1.k1 $K full x1 , 1 1 1 0 > /dev/null 2>&1 && python3 cgsum.py cg/v1.k1 dfs merge > out/e1-v1-serial-b0.l2.json
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
  --cachegrind-out-file=cg/v1.k8 $K full x1 , 8 32 1 0 > /dev/null 2>&1 && python3 cgsum.py cg/v1.k8 dfs_k merge > out/e1-v1-k8m32-b0.l2.json
rm -rf cg
