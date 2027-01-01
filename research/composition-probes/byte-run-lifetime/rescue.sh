#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
work=$(realpath "$1")
dir=$(realpath "$2")
date -u
python3 build.py "$work" R D & pid=$!
python3 build.py "$work" R J
wait "$pid"
(cd "$work" && sha256sum R?.bin RD/src/lib.rs RD/examples/measure.rs) > "$dir/rescue.sha256"
cp verify.rs "$work/RD/examples/verify.rs"
(cd "$work/RD" && RUSTFLAGS='' cargo build --release --locked --example verify)
"$work/RD/target/release/examples/verify" "$work/data" wiki reverse half text random r4 r20 r255 giant c06 c07 > "$dir/verify-R.txt"
python3 rescue.py "$work" "$dir/Rlimit.csv" limit 2>"$dir/Rlimit.err"
MALLOC_ARENA_MAX=2 python3 rescue.py "$work" "$dir/Rarena.csv" limit 2>"$dir/Rarena.err"
python3 rescue.py "$work" "$dir/R.csv" primary 2>"$dir/R.err"
python3 score.py "$dir/R.csv" > "$dir/R.txt"
date -u
