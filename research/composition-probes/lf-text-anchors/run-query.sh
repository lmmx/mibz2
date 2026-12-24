#!/bin/bash
set -euo pipefail
D=$(dirname "$(realpath "$0")")
exe=$(git rev-parse --show-toplevel)/target/jump-query/target/release/mibz2
test "$(sha256sum "$1" | cut -c1-64)" = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
test "$(sha256sum "$2" | cut -c1-64)" = 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf
taskset -c 0-3 "$exe" "$1" "$2" 13 4 10 4 > "$D/data/direct-13.tsv" 2> "$D/data/direct-13.txt"
