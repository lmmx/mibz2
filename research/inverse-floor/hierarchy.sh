#!/bin/bash
set -eu
cd "$(dirname "$0")"
./local.sh hierarchy
for i in 0 1 2;do
    ../../target/hierarchy ../../target/floor/{ar,mass}.bin "$i" 3 >"../../target/floor/hierarchy-$i.tsv" 2>"../../target/floor/hierarchy-$i.log" &
    pids[i]=$!
done
for p in "${pids[@]}";do wait "$p";done
head -1 ../../target/floor/hierarchy-0.tsv >hierarchy.tsv
awk 'FNR>1' ../../target/floor/hierarchy-[012].tsv | LC_ALL=C sort -s -nk1,1 >>hierarchy.tsv
cat ../../target/floor/hierarchy-[012].log >hierarchy.log
