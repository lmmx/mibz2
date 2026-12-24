#!/usr/bin/env bash
# Default local replay uses frozen outputs. No fresh timing.
set -euo pipefail
cd "$(dirname "$0")"
sha256sum -c --quiet SHA256SUMS
python3 -B ledger.py | cmp - prices.txt
python3 -B ledger.py default.tsv jcc32.tsv | cmp - measured.txt
python3 -B sensitivity.py | cmp - sensitivity.txt
python3 -B tiny.py | cmp - tiny.txt
if [ "$#" -gt 0 ]; then
    test "$1" = --live
    root=$(git rev-parse --show-toplevel)
    mkdir -p "$root/target"
    work=$(mktemp -d "$root/target/adjacent-check.XXXXXX")
    bash oracle.sh train > "$work/train"
    (cd "$work"; sha256sum -c -) < training.sha256
    rustc +1.99.1 -O -C overflow-checks=on --edition=2021 fit.rs -o "$work/fit"
    "$work/fit" < "$work/train" | cmp - tables.txt
    bash oracle.sh frozen | cmp - oracle.txt
    bash proof.sh
fi
echo 'Adjacent-link checks passed'
