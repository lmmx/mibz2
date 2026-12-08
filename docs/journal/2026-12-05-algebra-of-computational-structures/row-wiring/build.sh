#!/bin/sh
# Build the offline checker beside its intermediate objects.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
build=${1:?usage: build.sh BUILD_DIRECTORY}
mkdir -p "$build"
# EndMatches and load_prior are part of a frozen, standalone checker.
# Stop before its first corpus driver so that its main is never compiled here.
sed '/^void count_block(/,$d' "$here/../wiring-order/forced_cut_census.cpp" > "$build/prior_wire.hpp"
sed '/^struct Retained {/,$d' "$here/../assembly-checks/assembly_open_census.cpp" > "$build/column.cpp"
${CXX:-c++} -std=c++17 -O2 -c "$build/column.cpp" -o "$build/column.o"
${CXX:-c++} -std=c++17 -O2 -Wall -Wextra -Werror -I "$build" \
    "$here/census.cpp" "$build/column.o" -o "$build/census"
for name in terminal saturated propagation; do
    ${CXX:-c++} -std=c++17 -O2 -Wall -Wextra -Werror "$here/test_$name.cpp" -o "$build/test_$name"
    "$build/test_$name"
done
python3 "$here/toy.py"
