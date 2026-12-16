#!/bin/bash
# From a fresh clone with the pinned bench-data ref and historical objects.
set -euo pipefail
P=research/composition-probes/worker-survival-safe-stack
D=$P/direct
W=target/wide
T=target/simd-cert-2l/corpus
mkdir -p "$W" "$T"
PYTHONPATH="$D" python3 - <<'PY'
from geometry import stage, TMP
stage(TMP / "source")
PY
CARGO_PKG_VERSION=0.5.31 rustc --crate-name mibz2 --edition=2021 \
    --crate-type=rlib --cfg 'feature="out-scratch-flat"' -Copt-level=3 \
    "$W/source/src/lib.rs" -o "$W/libmibz2.rlib"
python3 - <<'PY'
import pathlib, runpy
make = runpy.run_path("research/composition-probes/simd-cert-adaptive-two-lane-entropy/make_corpora.py")
make["ensure_wikidata"](pathlib.Path("target/wide/libmibz2.rlib"))
PY
bzip2 -dc "$T/wikidata.bz2" >"$T/wiki.ref"
cargo run --locked --manifest-path "$W/source/Cargo.toml" --example ab -- gen "$T" 1
for i in {1..8}; do cat "$T/text.bz2"; done >"$T/text_x8.bz2"
python3 "$D/fixtures.py"
python3 "$D/cycles.py"
