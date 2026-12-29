#!/usr/bin/env bash
set -euo pipefail
D=$(dirname "$0")
arm=$1
out=$(realpath "$2")
target=${3:-"$W/$arm-cargo"}
if ! test -d "$W/src-$arm-tree"; then python3 "$D/stage.py" "$W" "$arm" tree; fi
cd "$W/src-$arm-tree"
export CARGO_TARGET_DIR=$target
test ! -e "$out/$arm-tests.log"
taskset -c 0-3 cargo test --offline --locked --tests -j2 -- --test-threads=3 >"$out/$arm-tests.log" 2>&1 || {
    tail -30 "$out/$arm-tests.log"
    exit 1
}
grep 'test result: ' "$out/$arm-tests.log"
