#!/bin/sh
# usage: prices.sh [BUILDER...] : cycles, slots and mispredicts of six tables, for the second of two blocks each of these pairs.
# ONLY=pattern takes the pairs that match it. (the lists of blocks come from `inplace/compare.sh`)
cd "$(dirname "$0")" || exit
B=${*:-shipped wide lean lane}
D=../../../../target/cfe-tables/lists
# corpus, the block before, the block. Wikidata 33, 28 and 72 are small ones, with pairs and triples off; runs 1 has triples off
for q in "wikidata 71 73" "wikidata 73 71" "wikidata 119 120" "wikidata 199 200" "wikidata 299 301" "wikidata 349 350" \
  "other/text 19 20" "other/text 39 40" "other/cargo 19 20" "other/cargo 32 33" "other/records 19 20" "other/random 19 20" "other/runs 0 1" \
  "wikidata 23 33" "wikidata 44 28" "wikidata 73 72" "hostile - -"; do
  case "$q" in *${ONLY:-}*) ;; *) continue ;; esac
  set -- $q
  x=$(awk -v i="$2" '$1 == i {print $3}' $D/$(basename $1) 2> /dev/null); y=$(awk -v i="$3" '$1 == i {print $3}' $D/$(basename $1) 2> /dev/null)
  for b in $B; do
    echo "$1 $3 $b $(timeout 55 ./run.sh $b 0 $1 $x $y | awk '$1 == 2 {print $2, $4, $6}')"
    rm -f ../../../../target/cfe-tables/traces/$b-0-${y:-hostile}.t
  done
done
