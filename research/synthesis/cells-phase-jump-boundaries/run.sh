#!/bin/sh
# Regenerate data/ from the pinned Wikidata corpus.
# Usage: sh research/synthesis/cells-phase-jump-boundaries/run.sh WIKIDATA_BZ2 [OUT_DIR]
# WIKIDATA_BZ2 must have SHA-256 82f65ace...c29915 (bench/wikidata.json; built from bench-data a0692452b6).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../.." && pwd)
corpus=$1
out=${2:-"$here/data"}
mkdir -p "$out"
cp "$here/phase_jump.rs" "$root/examples/cells_phase_jump.rs"
trap 'rm -f "$root/examples/cells_phase_jump.rs"' EXIT
(cd "$root" && RUSTUP_AUTO_INSTALL=0 cargo build --release --example cells_phase_jump)
"$root/target/release/examples/cells_phase_jump" verify > "$out/verify.txt"
"$root/target/release/examples/cells_phase_jump" corpus "$corpus" 65536 > "$out/wikidata_233.jsonl"
python3 "$here/summarise.py" "$out/wikidata_233.jsonl" > "$out/summary.txt"
gzip -9n -f "$out/wikidata_233.jsonl"
(cd "$out" && sha256sum verify.txt summary.txt wikidata_233.jsonl.gz > SHA256SUMS)
