#!/usr/bin/env bash
# Re-audit only. The raw timings are immutable evidence.
set -euo pipefail
cd "$(dirname "$0")"
case "${1:-}" in
    ""|--live) ;;
    *) echo 'use replay.sh [--live]' >&2; exit 2 ;;
esac
t=$(mktemp -d)
trap 'rm -rf -- "$t"' EXIT
rustfmt +1.99.1 --edition 2021 --config skip_children=true --check ./*.rs
python3 -B cost.py | cmp - budget.txt
python3 -B envelope.py | cmp - envelope.txt
for arm in a b c;do
    case "$arm" in
        a) flags=() ;;
        b) flags=(--cfg inline_cells) ;;
        c) flags=(--cfg multi_cells) ;;
    esac
    rustc +1.99.1 --edition 2021 -O -Dwarnings -C overflow-checks=on \
        "${flags[@]}" tiny.rs -o "$t/tiny"
    "$t/tiny" | cmp - wide.txt
    head -n4 wide.txt | cmp - tiny.txt
    python3 -B panel.py summary "$arm/census" | cmp - "$arm/summary"
    python3 -B cost.py "$arm/default.pairs" "$arm/jcc32.pairs" | cmp - "$arm/scores"
    for m in default jcc32; do
        head -n1 "$arm/controls" | cmp - "$arm/$m.reach"
    done
    if [[ "${1:-}" == --live ]];then
        w=$(bash build.sh "$arm")
        echo "export $arm $w"
        python3 -B asm.py "$w" > "$w/asm.txt"
        cmp "$w/rustc" "$arm/rustc"
        f=$(awk 'NR==1 {print NF}' "$arm/census")
        for m in default jcc32;do
            python3 -B panel.py audit "$w/$m" > "$w/$m.rows" 2> "$w/$m.log" || {
                tail -n25 "$w/$m.log" >&2
                exit 1
            }
            cmp "$arm/controls" "$w/$m.log"
            # B and C appended diagnostics. Keep A's original 22
            # columns, B's 25 and all 26 for C.
            cut -d' ' -f"1-$f" "$w/$m.rows" | cmp - "$arm/census"
            cut -d' ' -f1-16,19-26 "$w/$m.rows" | cmp - <(cut -d' ' -f1-16,19-26 c/census)
        done
    fi
    echo "verified $arm"
done
(cd ../../lean-bwt; lake build LeanBwt.Cost
    lake env lean -DwarningAsError=true ../composition-probes/cell-return-trace/Cells.lean)
echo 'Cells.lean verified'
