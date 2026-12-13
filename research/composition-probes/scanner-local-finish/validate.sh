#!/usr/bin/env bash
# Local checks only. All inputs are exact git archives. No timers in the source pins.
set -euo pipefail
p=$(dirname "$0")
previous=research/composition-probes/scanner-permission-wake
ref=4a70787f8f479cb373a66b625b34d76399106121
reg=b39814378079a873e1017ae15cf0fdd4173117e5
send=cc69c4afac663bc5ae96c1f4bb55b7b54c76d2cf
here=02bce1e975a90faf16a4a0c005bfd12471731169
git diff --exit-code "$ref" "$reg" -- src bench examples tests 'Cargo.*' .just
test "$(git rev-parse "$send^")" = "$reg"
test "$(git rev-parse "$here^")" = "$send"
test "$(git diff --name-only "$reg" "$here")" = src/parallel.rs
test "$(git diff --numstat "$send" "$here")" = $'1\t1\tsrc/parallel.rs'
git show "$send:src/parallel.rs" | sha256sum | grep -F 58ccb61518ed57799b6ea4c5e74d99dae7dfd3f376c2c4e14a08837d777c2f19
git show "$here:src/parallel.rs" | sha256sum | grep -F ecb7491909d44d645c0f859e59753ac9f39bcb96778db2c4d1e5527809dd7a38
mkdir -p target
root=$(mktemp -d "$PWD/target/check-local.XXXXXX")
echo "Results under $root"
python3 -B "$previous/fixtures.py" corpora/wikidata.bz2 "$root"
{
    for pair in stock:"$ref" send:"$send" here:"$here"; do
        arm=${pair%:*}
        mkdir "$root/$arm"
        git archive "${pair#*:}" src | tar -xf - -C "$root/$arm"
        lib="$root/lib$arm.rlib"
        rustc --edition=2021 -O --crate-type=rlib --crate-name=mibz2 "$root/$arm/src/lib.rs" -o "$lib"
        rustc --edition=2021 -O --extern "mibz2=$lib" "$p/reader.rs" -o "$root/read-$arm"
        for n in 6 7 8; do
            timeout 180s "$root/read-$arm" "$root/cases" "$n" > "$root/$arm-$n.out"
            if [[ "$arm-$n" = stock-6 ]]; then
                ln "$root/stock-6.out" "$root/stock.out"
                python3 -B "$previous/fixtures.py" corpora/wikidata.bz2 "$root" stock
            fi
            cmp "$root/stock.out" "$root/$arm-$n.out"
            echo "$arm $n parity"
            timeout 90s "$root/read-$arm" "$root/wiki" "$n" cancel
            echo "$arm $n early drop"
        done
    done
} | tee "$root/parity.txt"
cmp "$p/parity.txt" "$root/parity.txt"
python3 -B "$p/route.py" "$root" "$send" "$here" | tee "$root/witness.txt"
# Only the number of inline decisions on the live wiki schedule may vary.
for f in "$p/witness.txt" "$root/witness.txt"; do
    sed -E 's/^(here [678] wiki local) [1-9][0-9]*$/\1 positive/' "$f"
done > "$root/routes"
diff -u <(head -n 18 "$root/routes") <(tail -n 18 "$root/routes")
