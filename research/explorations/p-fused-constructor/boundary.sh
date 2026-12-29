#!/usr/bin/env bash
set -euo pipefail
d=$(cd "$(dirname "$0")" && pwd)
w=$1 arm=$2
tree=$w/boundary-$arm
mkdir -p "$w/results/$arm"
if [[ ! -d $tree ]]; then
    mkdir "$tree"
    (cd "$w/$arm" && tar --exclude=./target -cf - .) | tar -xf - -C "$tree"
fi
for src in closed tests; do cp "$w/$arm/src/joined/$src.rs" "$tree/src/joined/$src.rs"; done
cat "$d/boundary.rs" >>"$tree/src/joined/closed.rs"
cat "$d/boundary-helper.rs" >>"$tree/src/joined/tests.rs"
cd "$tree"
CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_OPT_LEVEL=0 \
    cargo test -j 2 --lib --locked --offline --target-dir "$w/boundary-build" \
    -- continuation_capacity_and_last_partial_batch maximum_claim_after_shipped_reader \
    strips_must_fit_before_speculation quick_tables_are_the_plain_ones --nocapture --test-threads=1
