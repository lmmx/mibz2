#!/usr/bin/env bash
set -euo pipefail
p=research/composition-probes/open-word-slack
w=target/open-word-slack
d=$w/source
mkdir -p "$d"
pin=1ac3b8100e6567a20608ca68c8df80f3dc0d3c1b
data=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
if ! git cat-file -e "$data^{commit}" 2>/dev/null; then
    git fetch --no-tags origin "$data"
fi
git archive "$data" windows/wikidata-20261019 | tar -xf - -C "$w"
git archive "$pin" Cargo.toml Cargo.lock src benches examples tests | tar -xf - -C "$d"
python3 "$p/stage.py" "$w" "$1"
export RUSTFLAGS="-C target-cpu=x86-64 -C target-feature=+avx2"
cargo build --release --locked --manifest-path "$d/Cargo.toml" --bin private
sha256sum "$d/target/release/private" "$w/$1.bz2"
