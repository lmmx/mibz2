#!/bin/bash
# Reuse the exact census LF reference. The timed binary has no access to that code.
set -euo pipefail
P=$(cd "$(dirname "$0")" && pwd)
W=$(realpath "$1")
(
    echo '#![allow(dead_code)]'
    sed '/^\/\/ Independent single-cycle/,$d' "$P/geometry.rs"
    cat "$P/query.rs"
) > "$W/questions.rs"
rustc +1.99.1 --edition 2021 -C opt-level=3 -C overflow-checks=on -D warnings "$W/questions.rs" -o "$W/questions"
for name in wikidata wikidata-h06; do
    "$W/questions" "$W/dumps/$name/direct/D" "$W/$name-D-orbits" "$W/$name-questions" > "$P/data/$name-questions.tsv"
    (cd "$W/$name-questions"; sha256sum ./*.q) > "$P/data/$name-questions.sha256"
    awk -F'\t' 'NR>1{n+=$6;m+=$6*$2;lost+=$2*(1-$6)}END{print NR-1,n,m,lost}' "$P/data/$name-questions.tsv"
done
