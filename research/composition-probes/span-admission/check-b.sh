#!/usr/bin/env bash
# Exercise a freshly linked release library. Build layouts with build.sh first.
set -euo pipefail
p=research/composition-probes/span-admission
dest="$p/vm-b"
git show b6e1733f8505860c775bfa73a3b70f9422848e51:src/stream_composed.rs | cmp - "$1/src/stream_composed.rs"
test "$1/target/release/deps/libmibz2.rlib" -nt "$1/src/stream_composed.rs"
bash "$p/boundaries.sh" "$1" 2>&1 | tee "$dest/boundaries.txt"
bash "$p/check.sh" "$1" 2>&1 | tee "$dest/differential-71.txt"
for seed in 72 73; do
    timeout 180 "$1/differential" "$seed" 75 corpora/wikidata.bz2 \
        research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2 \
        2>&1 | tee "$dest/differential-$seed.txt"
done
