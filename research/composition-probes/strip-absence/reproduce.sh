#!/usr/bin/env bash
# From a clone containing the two pinned objects and this probe.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
p="$PWD/research/composition-probes/strip-absence"
d=${1:?new absolute scratch directory}
[[ $d == /* && ! -e $d ]]
src=$d/src
blocks=$d/blocks
mkdir -p "$src"
v=4c76b4a2563bce0c73144de84bb75c16e1f48b81
inc=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
j=docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
git archive "$v" research/synthesis/{addresses,diagonal} "$inc" "$j" | tar -xf - -C "$src"
git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows/wikidata-20261019 | tar -xf - -C "$src"
python3 "$src/$j" "$src/windows/wikidata-20261019" "$blocks" | tee "$d/fixtures"
grep -F '431 CRC-checked blocks, corpus 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915' "$d/fixtures"

cd "$src/research/synthesis/addresses"
sed '/^--- verify.cpp/,$d' "$p/exclusion.patch" | patch -s -o reject.hpp defer.hpp
sed -n '/^--- verify.cpp/,$p' "$p/exclusion.patch" | patch -s -o audit.cpp verify.cpp
flags=(-O3 -std=c++17 -Wall -Wextra -Werror -I"$src/$inc" -mbmi2 -mavx2 -mpopcnt -fopenmp)
for b in 1 16; do
    g++ "${flags[@]}" "-DBINS=$b" audit.cpp -o "$d/audit-$b"
    OMP_NUM_THREADS=3 "$d/audit-$b" "$blocks" > "$d/$b.csv" 2>"$d/$b.log"
    cut -d, -f1-18 "$d/$b.csv" | cmp - actual.csv
    grep -x 'synthetic 192440' "$d/$b.log"
    g++ "${flags[@]}" "-DBINS=$b" -O1 -g -fsanitize=address,undefined -fno-sanitize-recover=all -fno-omit-frame-pointer audit.cpp -o "$d/safe-$b"
    OMP_NUM_THREADS=1 "$d/safe-$b" "$blocks" 5 >"$d/safe-$b.csv" 2>"$d/safe-$b.log"
    head -21 "$d/$b.csv" | cmp - "$d/safe-$b.csv"
    grep -x 'synthetic 192440' "$d/safe-$b.log"
done
# Withhold every mark. The verifier must fail at publication, then at demand.
(
    ulimit -c 0
    mkdir -p "$d/fault" "$d/diagonal"
    cp ../diagonal/{test,projection}.hpp "$d/diagonal"
    cp audit.cpp "$d/fault"
    for f in 'maybe(a,i)' 'probe || !hit'; do
        sed 's/a.symbol |= int(mask<<8);/(void)mask;/' reject.hpp >"$d/fault/reject.hpp"
        if [[ $f == probe* ]]; then
            sed -i 's/assert(maybe(a,i));/(void)i;/' "$d/fault/reject.hpp"
        fi
        g++ "${flags[@]}" -O1 -DBINS=16 "$d/fault/audit.cpp" -o "$d/broken"
        if OMP_NUM_THREADS=1 "$d/broken" "$blocks" > /dev/null 2>"$d/fault/log"; then exit 1; fi
        grep -F "$f" "$d/fault/log"
    done
)
for b in 1 16; do
    gzip -dc "$p/$b.csv.gz" | cmp - "$d/$b.csv"
done
cp "$p/cost.csv" "$d/cost.csv"
python3 "$p/score.py" "$d" | diff -u "$p/results.txt" -
if [[ ${2:-} == time ]]; then
    g++ "${flags[@]}" -I. "$p/charge.cpp" -o "$d/charge"
    cpu=$(python3 -c 'import os;print(min(os.sched_getaffinity(0)))')
    OMP_NUM_THREADS=1 taskset -c "$cpu" "$d/charge" "$blocks" > "$d/cost.csv"
    python3 "$p/score.py" "$d"
fi
