#!/bin/bash
set -euo pipefail
D=$(dirname "$(realpath "$0")")
exe=$(git rev-parse --show-toplevel)/target/jump-final/target/release/mibz2
test "$(sha256sum "$1" | cut -c1-64)" = 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
test "$(sha256sum "$2" | cut -c1-64)" = 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf
for mode in 11 10 12; do
    reps=10
    if [[ $mode == 12 ]]; then reps=0; fi
    taskset -c 0-3 "$exe" "$1" "$2" "$mode" 4 "$reps" 4 > "$D/data/direct-$mode.tsv" 2> "$D/data/direct-$mode.txt"
done
