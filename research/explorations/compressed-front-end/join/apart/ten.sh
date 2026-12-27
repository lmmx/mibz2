#!/usr/bin/env bash
# ten.sh ARM SET RUN: ten workers of the real pool that share one last level, by Cachegrind (the script of the audit of the join's prices, with
# its paths mended). ARM: S, J or A of build.sh; SET: x4 or wikidata; RUN: a number, for its name. First levels of 32 KiB, 8 ways, one last level
# of 20 MiB, 20 ways, no second level between. Threads run in turns, by --fair-sched: which plan waits depends on that. ten.py sums.
set -euo pipefail
top=$(cd "$(dirname "$0")/../../../../.." && pwd)
work=$top/target/cfe-apart out=$top/target/cfe-apart/ten; mkdir -p "$out"
arm=$1 set=$2 tag=$1-$2-$3
case $set in x4) f=$top/target/cfe-join-meter/in/x4.bz2 ;; wikidata) f=$top/corpora/wikidata.bz2 ;; esac
[[ -e $out/$tag.txt ]] && exit 0
nice valgrind --tool=cachegrind --cache-sim=yes --branch-sim=no --fair-sched=yes --I1=32768,8,64 --D1=32768,8,64 --LL=20971520,20,64 \
    --cachegrind-out-file="$out/$tag.cg" "$work/bin/$arm/waits" direct "$f" 10 > "$out/$tag.log" 2>&1
mv "$out/$tag.log" "$out/$tag.txt"
