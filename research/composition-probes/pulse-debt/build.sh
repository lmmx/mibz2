#!/usr/bin/env bash
set -euo pipefail
p=research/composition-probes/pulse-debt
w=${1:-target/pulse-debt}
mkdir -p "$w"
git archive 20ebec456a5533d8537f7d6d556d394a829d9d98 research/synthesis | tar -x -C "$w"
if [[ ! -d $w/blocks ]]; then
    git archive a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a windows | tar -x -C "$w"
    python3 docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py "$w/windows/wikidata-20261019" "$w/blocks"
fi
inc=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -O3 -mavx2 -mbmi2 -mpopcnt -Wall -Wextra -Werror -fsanitize=undefined -fno-sanitize-recover=all -I"$inc" -I"$w/research/synthesis" "$p/compiled.cpp" -o "$w/compiled"
"$w/compiled" "$w/blocks" > "$w/program.csv"
