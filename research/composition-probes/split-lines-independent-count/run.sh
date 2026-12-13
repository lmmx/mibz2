#!/usr/bin/env bash
# Independent recount of #3156's line visits. Run from the repository root with
# the original compressed corpus and III's verifier commit available.
# Usage: run.sh /absolute/new/directory
set -euo pipefail
d=${1:?new absolute scratch directory}
[[ $d == /* && ! -e $d ]]
mkdir -p "$d"
here=$PWD/research/composition-probes/split-lines-independent-count
pin=5eb1f214317b78aaefbffaeea15f84f11d90efe0
s=$d/research/inverse-floor
input=$PWD/corpora/wikidata.bz2
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $input" | sha256sum -c -
git archive "$pin" research/inverse-floor | tar -xf - -C "$d"
gzip -dc "$s/viewgrid256.tsv.gz" >"$d/selected.tsv"
gzip -dc "$s/viewproof.tsv.gz" | awk '$1==256' >"$d/original.tsv"
# One observer call per alternative, before the verifier prints its row.
sed -e '/^struct Check{/i#include "indep.hpp"' \
    -e '/^            std::cout<<k<<.*ex.lo/i\            indep::observe(i,r.group,l,q,bad);' \
    "$s/viewproof.cpp" >"$d/run.cpp"
test "$(grep -c 'indep::observe' "$d/run.cpp")" = 1
g++ -std=c++20 -O3 -mavx2 -mpclmul -mbmi2 -Wall -Wextra -Werror -pedantic \
    -I"$s" -I"$here" "$d/run.cpp" -o "$d/query" -l:libbz2.so.1.0
(cd "$d" && ./query "$input" selected.tsv 256 >checked.tsv 2>query.log)
cmp "$d/checked.tsv" "$d/original.tsv"
tail -2 "$d/query.log"
python3 "$here/compare.py" "$d/independent.tsv" \
    "$PWD/research/composition-probes/origin-tiles/carried.tsv.gz"
