#!/usr/bin/env bash
set -euo pipefail
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
lean -DwarningAsError=true Radix.lean
python3 prepare.py "$work/data" >"$work/fixtures"
diff -u fixtures.txt "$work/fixtures"
python3 bounds.py >"$work/counts"
diff -u counts.txt "$work/counts"
rustc --edition=2021 --test -O -Dwarnings probe.rs -o "$work/test"
"$work/test" --nocapture --test-threads=1 >&2
rustc --edition=2021 -O -Ctarget-cpu=native -Dwarnings probe.rs -o "$work/probe"
CHECK_ONLY=1 "$work/probe" "$work"/data/* >/dev/null
taskset -c "${CPU:-3}" "$work/probe" "$work"/data/*
