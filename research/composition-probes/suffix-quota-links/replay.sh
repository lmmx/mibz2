#!/usr/bin/env bash
# Integrity and exactness only. Never replaces raw clocks.
set -euo pipefail
cd "$(dirname "$0")"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
sha256sum --quiet -c SHA256SUMS
rustfmt +1.99.1 --edition 2021 --config skip_children=true --check ./*.rs
rustc +1.99.1 -O --edition 2021 -Dwarnings -C overflow-checks=on tiny.rs -o "$tmp/tiny"
"$tmp/tiny" | cmp - tiny.txt
python3 -B ledger.py | cmp - measured.txt
if [[ "${1:-}" == --live ]]; then
    bash oracle.sh train > "$tmp/train"
    echo "$(cat training.sha256)  $tmp/train" | sha256sum --quiet -c -
    rustc +1.99.1 --edition 2021 -O -C overflow-checks=on -Dwarnings fit.rs -o "$tmp/fit"
    "$tmp/fit" < "$tmp/train" | cmp - tables.txt
    bash oracle.sh frozen | cmp - oracle.txt
    bash time.sh > "$tmp/queue"
    wired=$(head -n1 "$tmp/queue")
    awk '{print $1,$2,$3,$4,$5,$6,$8,$9}' oracle.txt > "$tmp/arrows"
    awk '{print $1,$2,$3,$4,$5,$6,$7,$8}' "$wired/default.check" | cmp - "$tmp/arrows"
    bash writer.sh > "$tmp/emit"
    emitted=$(head -n1 "$tmp/emit")
    cmp writer.txt "$emitted/default.check"
    python3 -B challenge.py "$emitted" | cmp - guards.txt
    bash proof.sh
fi
echo 'Suffix quota checks passed'
