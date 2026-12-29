#!/usr/bin/env bash
# Regenerate decisions from frozen clocks, optionally rebuild both exact exports.
set -euo pipefail
cd "$(dirname "$0")"
t=$(mktemp -d)
trap 'rm -rf -- "$t"' EXIT
sha256sum --quiet -c SHA256SUMS
rustfmt +1.99.1 --edition=2021 --config skip_children=true --check ./*.rs
rustc +1.99.1 --edition 2021 -O -Dwarnings -C overflow-checks=on tiny.rs -o "$t/small"
"$t/small"|cmp - tiny.txt
python3 -B ledger.py | cmp - a/ledger
for mode in default jcc32; do
    head -n 1 a/controls | cmp - a/"$mode".reach
done
if [[ "${1:-}" == --live ]]; then
    w=$(bash build.sh a)
    echo "archive $w"
    python3 -B asm.py "$w" > "$w/asm.txt"
    cmp a/rustc "$w/rustc"
    for mode in default jcc32;do
        python3 -B ../cell-return-trace/panel.py audit "$w/$mode" > "$w/$mode.rows" 2> "$w/$mode.log" || {
            tail -n20 "$w/$mode.log" >&2
            exit 1
        }
        cmp a/census "$w/$mode.rows"
        cmp a/controls "$w/$mode.log"
    done
    (cd ../../lean-bwt; lake build LeanBwt.Cost
        lake env lean -DwarningAsError=true ../composition-probes/one-sided-promises/Owner.lean)
fi
echo 'One-sided induction verified'
