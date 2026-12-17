#!/usr/bin/env bash
# pair.sh OUT PROCS WORKERS ROUNDS ARM=BIN... : interleaved fresh processes, each verifying
# once against mibz2::decode and then timing ROUNDS calls.
out=$1; procs=$2; w=$3; rounds=$4; shift 4
C=/home/user/mibz2/corpora/wikidata.bz2
for p in $(seq 1 "$procs"); do
  for spec in "$@"; do
    arm=${spec%%=*}; bin=${spec#*=}
    "$bin" "$C" 4 "$w" "$rounds" "$arm" | sed "s/^/proc $p /" >> "$out"
  done
done
