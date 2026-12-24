#!/usr/bin/env bash
# From repo root, after building the comparison arms in $1.
set -euo pipefail
D=$(dirname "$(realpath "$0")")
S=$(realpath "${1:?pass the directory used with build.py}")
rustc -O --edition 2021 --test "$D/laps_check.rs" -o "$S/laps-test"
"$S/laps-test" --nocapture
for arm in paired-clock six-clock cursor-clock staged-clock; do
    file="$S/copy-$arm/src/bwt_paired.rs"
    test -f "$file"
    sed "s|path = \"paired.rs\"|path = \"$file\"|" "$D/paired_check.rs" > "$S/paired_check.rs"
    rustc -O --edition 2021 --test "$S/paired_check.rs" -o "$S/paired-test"
    echo "$arm"
    "$S/paired-test"
done
python3 "$D/corrupt.py" "$S/errors"
for arm in base guarded laps-count paired-clock six-clock cursor-clock staged-clock; do
    if [[ -x $S/$arm-errors ]]; then
        "$S/$arm-errors" "$S"/errors/*.bz2 > "$S/$arm.errors" 2> "$S/$arm-errors.diag"
        cmp "$S/base.errors" "$S/$arm.errors"
        (cd "$S"; sha256sum "$arm.errors")
    fi
done
if [[ -f $S/laps-count-errors.diag ]]; then
    awk '$1=="L" {n[$3]++}END{print "eligible results", n["true"], n["false"]}' "$S/laps-count-errors.diag"
fi
(cd "$S"; sha256sum -c "$D/results/errors.sha256")
(cd "$S/data"; sha256sum -c "$D/results/corpora.sha256")
