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
g++ -O2 -std=c++17 -Wall -Wextra -Werror -I"$tmp/$grammar" -I"$tmp/$src" research/composition-probes/exchange-seat-b/fibonacci-replay/check.cpp -o "$tmp/check"
if [[ ${1:-} == --corpus ]]; then
    corpus=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
    prepare=docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
    if ! git cat-file -e "$corpus^{commit}" 2>/dev/null; then git fetch --no-tags origin "$corpus"; fi
    git archive "$pin" "$prepare" | tar -xC "$tmp"
    git archive "$corpus" windows/wikidata-20261019 | tar -xC "$tmp"
    python3 "$tmp/$prepare" "$tmp/windows/wikidata-20261019" "$tmp/blocks" >&2
    "$tmp/check" "$tmp/blocks"
else
    "$tmp/check" "$@"
fi
