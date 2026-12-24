#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
d=research/composition-probes/implicit-first-link
rev=0b845988af982f1660138a36dc9152d2a9376f30
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2" | sha256sum -c - >&2
mkdir -p target
t=$(mktemp -d "$PWD/target/adjacent.XXXXXX")
git archive "$rev" Cargo.toml Cargo.lock src examples benches tests | tar -x -C "$t"
touch "$t/probe-export"
export CARGO_TARGET_DIR="$PWD/target/adjacent-build" CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16
case "$1" in
    train) mode=(); args=(measures) ;;
    frozen) mode=(--cfg frozen); args=(measures book) ;;
    *) exit 1 ;;
esac
python3 -B "$d/stage.py" "$t" "${args[@]}"
(cd "$t"; cargo rustc --locked --release --lib -- --check-cfg 'cfg(frozen)' --check-cfg 'cfg(paid)' "${mode[@]}")
rustc -O --edition=2021 "$t/examples/probe.rs" --extern "mibz2=$CARGO_TARGET_DIR/release/libmibz2.rlib" -L "dependency=$CARGO_TARGET_DIR/release/deps" -o "$t/probe"
"$t/probe" corpora/wikidata.bz2
echo "Export $t" >&2
