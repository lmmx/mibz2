#!/usr/bin/env bash
# From the repository root, with the four git objects available.
set -euo pipefail
p=$(cd "$(dirname "$0")" && pwd)
v=c5e9e2e3369ae4d116e08b8739b0b8248360bd92
supplied=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
library=069ced90252dba71c38bcd62ec079c1503f07c39
d=${1:?absolute empty scratch directory}
mkdir -p "$d"
test ! -e "$d/material"
mkdir "$d/material"
inc=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
j=docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
git archive "$v" "$j" "$inc" research/synthesis/{closing,feedback,chains,diagonal} | tar -xf - -C "$d/material"
git archive "$supplied" windows/wikidata-20261019 | tar -xf - -C "$d/material"
git archive "$library" src | tar -xf - -C "$d/material"
(
    cd "$d/material"
    python3 "$j" windows/wikidata-20261019 "$d/blocks" | tee "$d/fixtures"
    grep -F '431 CRC-checked blocks, corpus 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915' "$d/fixtures"
    rustc --edition=2021 --crate-type=rlib --crate-name mibz2 -O src/lib.rs -o "$d/libmibz2.rlib"
)
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$d/material/$inc" -I"$d/material" \
    -mbmi2 -mavx2 -mpopcnt "$p/grant.cpp" -o "$d/extract"
"$d/extract" "$d/blocks" > "$d/pages"
sha256sum "$d/pages"
echo "54f6f462a5dab92209f40caca514a1b261c1ff9a167d86f9003b0ad3faab6ab0  $d/pages" | sha256sum -c -
python3 "$p/shape.py" "$d" > "$d/shape.txt"
cmp "$d/shape.txt" "$p/results/shape.txt"
test "$(cat "$d/selected")" = 16
rustc --edition=2021 -C opt-level=3 -C target-cpu=native -D warnings \
    --extern "mibz2=$d/libmibz2.rlib" "$p/price.rs" -o "$d/price"
python3 "$p/report.py" "$p/results" | diff -u "$p/results/summary.txt" -
arrival=c400291cd9d68bccef6c2e481be2694bfeccc3ea
a="$d/arrival"
mkdir -p "$a"
git archive "$arrival" research/synthesis/{arrival_bank,pull,closing,feedback,chains,diagonal} "$inc" | tar -xf - -C "$a"
h="$a/research/synthesis/arrival_bank"
# Instrument only the private copy. Observe each final store and each live read.
sed -i -e '/location\[x+j\]=value+j;/a\            observe(x+j,value+j);' \
    -e '/else{x=p.read(x,out,g.n-out.size());probes++;}/s/probes++;/probes++; observe_read();/' "$h/resident.hpp"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$a/$inc" -I"$h" \
    -mbmi2 -mavx2 -mpopcnt "$p/lag.cpp" -o "$d/lag"
"$d/lag" "$d/blocks" "$d/arrivals.csv" > "$d/program.csv"
cmp "$h/actual.csv" "$d/program.csv"
cmp "$d/arrivals.csv" "$p/results/arrivals.csv"
python3 "$p/lag.py" "$d/arrivals.csv" | diff -u "$p/results/arrivals.txt" -
if [[ ${2:-archive} == measure ]]; then
    bzip2 -dc corpora/wikidata.bz2 > "$d/raw"
    echo "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf  $d/raw" | sha256sum -c -
    for core in 1 3; do
        taskset -c "$core" "$d/price" "$d/pages" "$d/raw" > "$d/samples-$core"
        test "$(wc -l < "$d/samples-$core")" = 15517
    done
    python3 "$p/report.py" "$d"
fi
