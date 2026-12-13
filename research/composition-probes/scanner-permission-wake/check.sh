#!/usr/bin/env bash
# Local checks only. Start at the root with all three commits present.
set -euo pipefail
p=research/composition-probes/scanner-permission-wake
ref=80daa32f4d69c08b97687e4490dd3ed344973bc9
reg=86be0208c1aff7df816af4700cd0c93bbb40164a
take=cb584ad7365414633f90d48e2f0b9651167f61ab
wake=eee377281ae2d7b8de12caaec230106cf7ff6a89
test "$(git rev-parse "$wake^")" = "$take"
test "$(git rev-parse "$take^")" = "$reg"
test "$(git diff --name-only "$ref" "$reg")" = frontier/claims/scanner-permission-wake.toml
for pin in "$take" "$wake"; do
    test "$(git diff --name-only "$reg" "$pin")" = src/parallel.rs
done
test "$(git diff --numstat "$take" "$wake")" = $'3\t0\tsrc/parallel.rs'
git show "$take:src/parallel.rs" | sha256sum | grep -F b67af6c3d3c7bb5aac2dace77ccd38703fb4ad4cfb1be6a0996588fc3b42e9db
git show "$wake:src/parallel.rs" | sha256sum | grep -F a2072cda4ab8c4f40fadf40e89e615079354bf776ea33b24ef5a869a62a7648e
mkdir -p target
root=$(mktemp -d "$PWD/target/check-permissions.XXXXXX")
echo "Results under $root"
python3 -B "$p/fixtures.py" corpora/wikidata.bz2 "$root"
for pair in stock:"$ref" take:"$take" wake:"$wake"; do
    bash "$p/differential.sh" "$root" "${pair%:*}" "${pair#*:}"
done | tee "$root/parity.txt"
cmp "$root/parity.txt" "$p/parity.txt"
python3 -B "$p/route.py" "$root" "$take" "$wake"
