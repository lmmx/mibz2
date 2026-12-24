#!/bin/bash
# Build with build.sh OUT matched first, after the main owned_check.sh comparison.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
corpus=$2
test -s "$out/mut.bz2"
test -s "$out/mixed.bz2"
python3 "$here/machine.py" "$out" matched
for layout in default jcc; do
    (
        cd "$out/matched"
        if [[ $layout == jcc ]]; then export RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
        CARGO_TARGET_DIR="$out/matched-$layout" cargo build --locked -j2 --release --example owned_check
    )
    "$out/base-$layout/release/examples/owned_check" "$out/mut.bz2" mutate > "$out/stock.stream"
    for mode in 0 3; do
        CONSUMER_MODE=$mode "$out/matched-$layout/release/examples/owned_check" "$out/mut.bz2" mutate > "$out/consumer.stream"
        cmp "$out/stock.stream" "$out/consumer.stream"
        echo "$layout mode $mode: 1024 edits and source fault match"
        sha256sum "$out/consumer.stream"
    done
    rm "$out/stock.stream" "$out/consumer.stream"
done
for data in "$out/mixed.bz2" "$corpus"/{wikidata,distinct}.bz2; do
    bzip2 -dc "$data" > "$out/want"
    for layout in default jcc; do
        for mode in 0 3; do
            echo "$layout mode $mode"
            CONSUMER_MODE=$mode "$out/matched-$layout/release/examples/owned_check" "$data" "$out/want"
        done
    done
done
rm "$out/want"
