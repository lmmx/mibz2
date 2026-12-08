#!/usr/bin/env bash
cd /tmp/wf
for id in A_base B_popcnt C_native D_bytecum E_bytecum_native; do
  s=$(date +%s)
  taskset -c 2 ./bin-$id benchwf /tmp/wf/corp/wikidata-base.bz2 --repeats 7 --split heldout --raw-tsv res/heldout_$id.tsv > res/heldout_$id.txt 2>&1
  echo "$id rc=$? secs=$(( $(date +%s) - s ))" >> res/bench-rc.txt
done
echo DONE >> res/bench-rc.txt
