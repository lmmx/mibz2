#!/usr/bin/env bash
# Recompute the proof and the charged screen. No physical timing.
set -euo pipefail
cd "$(dirname "$0")"
d="$PWD"
root=$(git rev-parse --show-toplevel)
sha256sum --quiet -c SHA256SUMS
rustfmt +1.99.1 --edition 2021 --check src/main.rs route.rs
python3 -B orders.py | cmp - audit/orders.txt
python3 -B verify_theorems.py | cmp - audit/exhaustive.txt
python3 -B price.py | cmp - audit/price.txt
(
    cd "$root/research/lean-bwt"
    export LEAN_NUM_THREADS=2
    lake build LeanBwt.Cost LeanBwt.LiteralMonotone
    lake env lean -DwarningAsError=true "$d/Crossing.lean"
)
if [[ "${1:-}" == --live ]]; then
    log=$(mktemp)
    trap 'rm -f -- "$log"' EXIT
    bash routes.sh > "$log"
    t=$(head -1 "$log")
    echo "Disposable export $t"
    for name in manifest wd.route prefix.route; do cmp "audit/$name" "$t/$name"; done
    # Bind the comparison binary to the same archived mibz2 dependency as
    # the direct-route counters, even if the parent crate has since changed.
    dst="$t/$(git rev-parse --show-prefix)"
    mkdir -p "$dst"
    cp -R src Cargo.lock Cargo.toml "$dst"
    opts=(--manifest-path "$dst/Cargo.toml" --target-dir "$t/probe" --release --locked)
    cargo +1.99.1 clippy "${opts[@]}" -- -Dwarnings
    cargo +1.99.1 build "${opts[@]}"
    exe="$t/probe/release/psi-m-two-strand-closure-algebra"
    for name in wd prefix; do
        input="$root/corpora/wikidata.bz2"
        if [[ "$name" == prefix ]]; then input="$t/prefix.bz2"; fi
        "$exe" "$input" "$t/$name.route" "$t/$name" "$name" > "$t/$name.checked"
        cmp "audit/$name.checked" "$t/$name.checked"
        cmp "audit/$name.rows" "$t/$name.rows"
        xz -dc "audit/$name.splits.xz" | cmp - "$t/$name.splits"
        echo "$name route, ordered maps, byte and checksum checks passed"
    done
fi
echo 'Shared-queue bound verified'
