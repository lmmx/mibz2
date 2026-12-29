#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
out=$1
for q in 25000 100000; do
    list=(stock fr f1 fj1)
    if ((q==100000)); then list=(fj1 f1 fr stock); fi
    if [[ -n ${RP_ARM:-} ]]; then list=("$RP_ARM"); fi
    for arm in "${list[@]}"; do
        f="$out/shared-$q-$arm"
        test ! -e "$f.cg.gz"
        valgrind --tool=callgrind --fair-sched=yes --scheduling-quantum="$q" --simulate-wb=yes --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64 --callgrind-out-file="$W/shared-$q-$arm.cg" "$W/$arm-direct" "$W/train.bz2" - 1 10 1 >"$f.out" 2>"$f.log" || { tail -16 "$f.log"; exit 1; }
        grep -q '^ok 0 10 [0-9]* 105300105 fe5074d5654dddc1$' "$f.out"
        gzip -nc "$W/shared-$q-$arm.cg" >"$f.cg.gz"
        echo "$q $arm"
        grep -E '^events:|^totals:' "$W/shared-$q-$arm.cg"
    done
done
