#!/usr/bin/env bash
# Exercise the exact policies locally, including real kernel placement and a refused syscall.
set -euo pipefail
python3 -c 'import os; assert len(os.sched_getaffinity(0)) >= 4, "at least four allowed CPUs are needed for the mask test"'
p=$(dirname "$0")
base=research/composition-probes
prev="$base/scanner-permission-wake"
reader="$base/scanner-local-finish/reader.rs"
stock=9e7f61681b274dccb7d64c51e11b01a62e1cf06e
reg=8b1c17fbcaffb3eac55e9675947d9c91419134e9
issuer=b772bec115f1d46c3ad7f6020575ad7b1af7336d
worker=ad7679f133286f082a269952a2d4f029ece5a7e4
git diff --exit-code "$stock" "$reg" -- src bench examples tests 'Cargo.*' .just
test "$(git rev-parse "$issuer^")" = "$reg"
test "$(git rev-parse "$worker^")" = "$reg"
test "$(git diff --name-only "$reg" "$worker")" = $'Cargo.toml\nsrc/parallel.rs'
test "$(git diff --numstat "$issuer" "$worker")" = $'1\t1\tsrc/parallel.rs'
git show "$issuer:src/parallel.rs" | sha256sum | grep -F 9a8543c08bb1af97de2ff7a7101b25bba5ae4c69d8dfe5231aa5ca9e9ff7d6ab
git show "$worker:src/parallel.rs" | sha256sum | grep -F c88c791c5799c626a8fd1473253c45262cc78dc89bf3ae760de396eccf0057bb
git show "$worker:Cargo.toml" | sha256sum | grep -F 44ee5191165dde2fd900cd6e39baffe54a19422a34a2c5bdd3d3e12a7fec7577
sha256sum "$reader" | grep -F 2c688a44822c2d36f6ff928813eb07b445d6c5844ab9923340665352377446ce
mkdir -p target
root=$(mktemp -d "$PWD/target/check-swap.XXXXXX")
echo "Results under $root"
python3 -B "$prev/fixtures.py" corpora/wikidata.bz2 "$root"
{
    for pair in stock:"$stock" issuer:"$issuer" worker:"$worker"; do
        arm=${pair%:*}
        mkdir "$root/$arm"
        git archive "${pair#*:}" src | tar -xf - -C "$root/$arm"
        lib="$root/lib$arm.rlib"
        cfg=()
        if [[ "$arm" != stock ]]; then cfg=(--cfg 'feature="scan-oracle"'); fi
        rustc --edition=2021 -O --crate-type=rlib --crate-name=mibz2 "${cfg[@]}" "$root/$arm/src/lib.rs" -o "$lib"
        rustc --edition=2021 -O --extern "mibz2=$lib" "$reader" -o "$root/read-$arm"
        for n in 6 7 8; do
            timeout 180s "$root/read-$arm" "$root/cases" "$n" > "$root/live.out"
            if [[ "$arm-$n" = stock-6 ]]; then
                mv "$root/live.out" "$root/stock.out"
                python3 -B "$prev/fixtures.py" corpora/wikidata.bz2 "$root" stock
            else
                cmp "$root/stock.out" "$root/live.out"
            fi
            echo "$arm $n parity"
            timeout 90s "$root/read-$arm" "$root/wiki" "$n" cancel
            echo "$arm $n early drop"
        done
    done
} | tee "$root/parity.txt"
cmp "$p/parity.txt" "$root/parity.txt"
python3 -B "$p/placement.py" "$root" | tee "$root/placement.txt"
bash "$p/refuse.sh" "$root" |tee "$root/refused.txt"
cmp "$p/refused.txt" "$root/refused.txt"
