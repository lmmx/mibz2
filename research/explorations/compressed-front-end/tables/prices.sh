#!/bin/sh
# usage: prices.sh [BUILDER...] : cycles, slots and mispredicts of six tables, for the second of two blocks each of eight pairs
cd "$(dirname "$0")" || exit
B=${*:-shipped wide lean flip levels}
D=../../../../target/cfe-tables/lists
p() { # corpus, the indices of the block before and the block
  x=$(awk -v i="$2" '$1 == i {print $3}' $D/$(basename $1)); y=$(awk -v i="$3" '$1 == i {print $3}' $D/$(basename $1))
  for b in $B; do
    echo "$1 $3 $b $(timeout 55 ./run.sh $b 0 $1 $x $y | awk '$1 == 2 {print $2, $4, $6}')"
  done
}
for q in "wikidata 71 73" "wikidata 73 71" "wikidata 199 200" "wikidata 349 350" "other/text 19 20" "other/cargo 19 20" "other/records 19 20" "other/random 19 20"; do
  p $q
done
