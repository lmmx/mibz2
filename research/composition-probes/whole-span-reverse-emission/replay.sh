#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
pin=5f25620a9e72d8b19ec19b1b4b13856ed4cbb672
corpus=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
dir=research/composition-probes/whole-span-reverse-emission
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
if ! git cat-file -e "$pin^{commit}" 2>/dev/null; then git fetch --no-tags origin "$pin"; fi
grammar=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
src=research/synthesis
git archive "$pin" "$grammar/bzip_column.hpp" "$src/diagonal/test.hpp" "$src/diagonal/projection.hpp" "$src/differences/recipe.hpp" "$src/differences/emit.hpp" "$src/differences/demand.hpp" | tar -xC "$tmp"

CXXFLAGS="-O3 -std=c++17 -Wall -Wextra -Werror -I$tmp/$grammar -I$tmp/$src"
g++ $CXXFLAGS "$dir/probe.cpp" -o "$tmp/probe"
g++ $CXXFLAGS "$dir/cmd_graph_diag.cpp" -o "$tmp/cmd_graph_diag"
g++ $CXXFLAGS "$dir/scc_attribution.cpp" -o "$tmp/scc_attribution"

mode=${1:---all}
if [[ "$mode" == --synthetic ]]; then
    "$tmp/probe"
    "$tmp/cmd_graph_diag"
    "$tmp/scc_attribution"
    exit 0
fi

prepare=docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py
if ! git cat-file -e "$corpus^{commit}" 2>/dev/null; then git fetch --no-tags origin "$corpus"; fi
git archive "$pin" "$prepare" | tar -xC "$tmp"
git archive "$corpus" windows/wikidata-20261019 | tar -xC "$tmp"
python3 "$tmp/$prepare" "$tmp/windows/wikidata-20261019" "$tmp/blocks" >&2

case "$mode" in
    --scc) "$tmp/probe" "$tmp/blocks" ;;
    --cmd-graph) "$tmp/cmd_graph_diag" "$tmp/blocks" ;;
    --bench) taskset -c 0 "$tmp/probe" --bench "$tmp/blocks" ;;
    --attr) taskset -c 0 "$tmp/scc_attribution" "$tmp/blocks" ;;
    --all)
        "$tmp/probe" "$tmp/blocks"
        "$tmp/cmd_graph_diag" "$tmp/blocks"
        taskset -c 0 "$tmp/probe" --bench "$tmp/blocks"
        taskset -c 0 "$tmp/scc_attribution" "$tmp/blocks"
        ;;
    *) echo "usage: $0 [--synthetic|--scc|--cmd-graph|--bench|--attr|--all]" >&2; exit 2 ;;
esac
