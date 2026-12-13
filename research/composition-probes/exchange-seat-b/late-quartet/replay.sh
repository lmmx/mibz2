#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
pin=27dd6a2a03bdbeb97ff40bc5bd1b195854fe553a
if ! git cat-file -e "$pin^{commit}" 2>/dev/null; then
    git fetch --no-tags origin "$pin"
fi
diagonal=research/synthesis/diagonal
grammar=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
git archive "$pin" "$diagonal/test.hpp" "$diagonal/projection.hpp" "$grammar" | tar -xC "$scratch"
g++ -O2 -std=c++17 -Wall -Wextra -Werror -I"$scratch/$diagonal" -I"$scratch/$grammar" \
    research/composition-probes/exchange-seat-b/late-quartet/check.cpp -o "$scratch/check"
"$scratch/check"
