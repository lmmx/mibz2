#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"/../..
h=ea9776c5fd0a7773591a8fc3724543c3e58da03a
git cat-file -e "$h^{commit}" || git fetch -q --no-tags origin "$h"
src=target/floor/independent
mkdir -p "$src"
for path in sew/{loose,scan} recency/local anonymous/tape diagonal/{test,exchange,projection};do
   mkdir -p "$src/${path%/*}"
   git show "$h:research/synthesis/$path.hpp" >"$src/$path.hpp"
done
if [[ ${1:-} == ranks ]]; then
    python3 research/inverse-floor/observe.py "$src/sew/loose.hpp"
    opt=-DRANK_AUDIT
else
    opt=
fi
inc=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
git show "$h:$inc/bzip_column.hpp" >"$src/bzip_column.hpp"
g++ $opt -O3 -march=skylake -std=c++17 -I"$src" -I"$inc" research/inverse-floor/encounter.cpp -o target/encounter
rustc --edition 2021 -O --extern mibz2=target/floor/libmibz2.rlib research/foundations/connection-halving/entropy.rs -o target/entropy
