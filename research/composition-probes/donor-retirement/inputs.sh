#!/usr/bin/env bash
# Run at repository root. Both upstream pins must be available locally.
set -euo pipefail
pin=e7a000538220a5ec56dc71e69ffb102b7f63d21b
out=target/donor-retirement
mkdir -p "$out"
for f in burst.hpp firstwrite.hpp export.rs lap.rs; do
    git show "$pin:research/inverse-floor/$f" > "$out/$f"
done
git diff --exit-code 130d6b45e -- src
echo '82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  corpora/wikidata.bz2' | sha256sum -c - >&2
python3 -c 'import bz2, pathlib; pathlib.Path("target/donor-retirement/raw").write_bytes(bz2.decompress(pathlib.Path("corpora/wikidata.bz2").read_bytes()))'
cargo build --release --locked --lib
rustc --edition 2021 -O "$out/export.rs" --extern mibz2=target/release/libmibz2.rlib -L dependency=target/release/deps -o "$out/export"
"$out/export" corpora/wikidata.bz2 "$out/raw" "$out/runs" "$out/ref"
