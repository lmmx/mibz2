#!/usr/bin/env bash
# Exercise the exact policies locally, including real kernel placement and a refused syscall.
set -euo pipefail
p=$(dirname "$0")
base=research/composition-probes
prev="$base/scanner-permission-wake"
reader="$base/scanner-local-finish/reader.rs"
stock=b435dc1318b85dd73c918449de6e5ad2bd604175
reg=d05799cdabbe76dd675bf5ad83ecab412894e569
end=cc9e9a9817d6ba4f26a9e2b1df105acff6182a8b
inner=97c58e60f937e3482dc850f24a7a1c2a7d9f3674
git diff --exit-code "$stock" "$reg" -- src bench examples tests 'Cargo.*' .just
test "$(git rev-parse "$end^")" = "$reg"
test "$(git rev-parse "$inner^")" = "$end"
test "$(git diff --name-only "$reg" "$inner")" = $'Cargo.toml\nsrc/parallel.rs'
test "$(git diff --numstat "$end" "$inner")" = $'1\t1\tsrc/parallel.rs'
git show "$end:src/parallel.rs" | sha256sum | grep -F 06313ac6873eccdb97258f9f368e57b9f3f61dd4c8f3d0a4cff2139f6356f845
git show "$inner:src/parallel.rs" | sha256sum | grep -F 41f0679a1d82b2e76462e7b0597aebb7f31cd11a5e814bc466e140a91aae5949
git show "$inner:Cargo.toml" | sha256sum | grep -F c3a55e0ac6dd78ff8b482dc9f66a434905747ed750fecfc95ebb47ca30596178
sha256sum "$reader" | grep -F 2c688a44822c2d36f6ff928813eb07b445d6c5844ab9923340665352377446ce
mkdir -p target
root=$(mktemp -d "$PWD/target/check-edge.XXXXXX")
echo "Results under $root"
python3 -B "$prev/fixtures.py" corpora/wikidata.bz2 "$root"
{
    for pair in stock:"$stock" end:"$end" inner:"$inner"; do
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
