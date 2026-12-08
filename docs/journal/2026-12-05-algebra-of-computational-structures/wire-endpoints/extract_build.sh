#!/bin/sh
# Build only the offline dense FL recorder. No production code uses the trace.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
work=${1:?usage: extract_build.sh BUILD_DIRECTORY}
mkdir -p "$work"
sed '/^struct Retained {/,$d' "$here/../assembly-checks/assembly_open_census.cpp" > "$work/column.cpp"
sed '/^struct Endpoint {/,$d' "$here/../group-ranking/group_census.cpp" > "$work/record.hpp"
"${CXX:-c++}" -std=c++17 -O2 -Wall -Wextra -Werror -I "$work" \
    "$here/extract_events.cpp" "$work/column.cpp" -o "$work/extract_events"
