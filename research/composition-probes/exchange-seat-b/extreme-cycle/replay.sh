#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
pin=5f25620a9e72d8b19ec19b1b4b13856ed4cbb672
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if ! git cat-file -e "$pin^{commit}" 2>/dev/null; then git fetch --no-tags origin "$pin"; fi
grammar=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
src=research/synthesis
git archive "$pin" "$grammar/bzip_column.hpp" "$src/diagonal/test.hpp" "$src/diagonal/projection.hpp" "$src/differences/recipe.hpp" "$src/differences/emit.hpp" "$src/differences/demand.hpp" | tar -xC "$tmp"
g++ -O2 -std=c++17 -Wall -Wextra -Werror -I"$tmp/$grammar" -I"$tmp/$src" research/composition-probes/exchange-seat-b/extreme-cycle/check.cpp -o "$tmp/check"
"$tmp/check"
