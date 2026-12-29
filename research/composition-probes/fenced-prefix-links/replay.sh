#!/usr/bin/env bash
# Quick replay of the frozen, paired observations. No wall timing or network.
set -euo pipefail
cd "$(dirname "$0")"
r=whole/results
sha256sum -c --quiet SHA256SUMS
python3 -B cost.py | cmp - prices.txt
python3 -B cost.py scalar-{default,jcc32}.tsv vector-{default,jcc32}.tsv | cmp - measured.txt
python3 -B tiny.py | cmp - tiny.txt
python3 -B whole/score.py "$r"/{default.calls,jcc32.calls,memory.txt} | cmp - "$r"/score
python3 -B ledger.py | cmp - "$r"/ledger
if [ "$#" -gt 0 ]; then
    test "$1" = --live
    root=$(git rev-parse --show-toplevel)
    mkdir -p "$root/target"
    work=$(mktemp -d "$root/target/fence-check.XXXXXX")
    bash oracle.sh train > "$work/training"
    echo "$(cat training.sha256)  $work/training" | sha256sum -c -
    rustc +1.99.1 -O -C overflow-checks=on --edition=2021 fit.rs -o "$work/fit"
    "$work/fit" < "$work/training" | cmp - tables.txt
    bash oracle.sh frozen | cmp - oracle.txt
    proof="$PWD/Fence.lean"
    (cd "$root/research/lean-bwt" && lake build LeanBwt.Cost && lake env lean -DwarningAsError=true "$proof")
fi
echo 'Fenced prefix checks passed'
