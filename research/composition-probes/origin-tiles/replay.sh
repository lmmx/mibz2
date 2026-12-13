#!/usr/bin/env bash
# Repository root, original compressed pin and the named source revision.
set -euo pipefail
d=${1:?new absolute scratch directory}
[[ $d == /* && ! -e $d ]]
mkdir -p "$d"
p=$PWD/research/composition-probes/origin-tiles
s=$d/research/inverse-floor
input=$PWD/corpora/wikidata.bz2
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $input" | sha256sum -c -
git archive 5eb1f214317b78aaefbffaeea15f84f11d90efe0 research/inverse-floor | tar -xf - -C "$d"
gzip -dc "$s/viewgrid256.tsv.gz" >"$d/selected.tsv"
gzip -dc "$s/viewproof.tsv.gz" |awk '$1==256' >"$d/original.tsv"
sed -e '/^struct Check{/i#include "tiles.hpp"' -e '/^            std::cout<<k<<.*ex.lo/i\            if(!bad)tiles::collect(i,r.group,l,q,left,right);' "$s/viewproof.cpp" > "$d/run.cpp"
grep -F 'tiles::collect' "$d/run.cpp"
g++ -std=c++20 -O3 -mavx2 -mpclmul -mbmi2 -Wall -Wextra -Werror -pedantic -I"$s" -I"$p" "$d/run.cpp" -o "$d/query" -l:libbz2.so.1.0
(cd "$d" && ./query "$input" selected.tsv 256 >checked.tsv 2>query.log)
cmp "$d/checked.tsv" "$d/original.tsv"
tail -3 "$d/query.log"
gzip -dc "$p/counts.tsv.gz" |cmp - "$d/counts.tsv"
gzip -dc "$p/carried.tsv.gz" |cmp - "$d/carried.tsv"
python3 "$p/score.py" "$d" |diff -u "$p/result.txt" -
python3 "$p/carry.py" "$d" |diff -u "$p/carry.txt" -
