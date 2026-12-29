#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/composition-probes/suffix-quota-links
rev=552d93e693ba3af6d21c331f1ba16c41e2e50ef6
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c - >&2
mkdir -p target
t=$(mktemp -d "$PWD/target/quota.XXXXXX")
git archive "$rev" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
touch "$t/probe-export"
export CARGO_TARGET_DIR="$PWD/target/quota-build" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
case "$1" in
    train) mode=(); args=() ;;
    frozen) mode=(--cfg frozen); args=(grammar book) ;;
    *) exit 1 ;;
esac
python3 -B "$d/stage.py" "$t" "${args[@]}"
(cd "$t"; cargo +1.99.1 rustc --locked --release --lib -- --check-cfg 'cfg(frozen)' --check-cfg 'cfg(paid)' "${mode[@]}")
rustc +1.99.1 -O --edition=2021 "$t/examples/probe.rs" --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" -L "dependency=$CARGO_TARGET_DIR/release/deps" -o "$t/probe"
"$t/probe" corpora/wikidata.bz2
echo "Export $t" >&2
