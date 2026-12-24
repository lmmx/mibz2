#!/usr/bin/env bash
# Run from the repository root with origin/bench-data fetched.
set -euo pipefail
dir=research/permutation-product-probes/schur-strip-complement
export SCHUR_INPUTS="$PWD/target/inputs" SCHUR_COSTS="$PWD/research/cost-map/results/block-costs.tsv"
mkdir -p "$SCHUR_INPUTS"
git archive 21f17ee6f953542e4b5af5fb3642739f47c90245 windows/wikidata-20261019 prefix/wikidata-20261214/c06.bin | tar -x -C "$SCHUR_INPUTS"
python3 - <<'PY'
import hashlib, json, os, pathlib
for manifest, key, directory in [('wikidata','windows','windows_dir'),('wikidata-distinct','chunks','chunks_dir')]:
    data = json.loads(pathlib.Path(f'bench/{manifest}.json').read_text())
    for panel in data[key]:
        if key == 'chunks' and panel['name'] != 'c06':
            continue
        source = pathlib.Path(os.environ['SCHUR_INPUTS'])/data[directory]/(panel['name']+'.bin')
        if hashlib.sha256(source.read_bytes()).hexdigest() != panel['sha256']:
            raise SystemExit(f'input mismatch {source}')
PY
for build in default jcc32; do
    export RUSTFLAGS="" CARGO_TARGET_DIR="$PWD/$dir/harness/target"
    if [[ $build == jcc32 ]]; then
        export RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"
        CARGO_TARGET_DIR+=/jcc
    fi
    args=(test --release --manifest-path "$dir/harness/Cargo.toml" --bin deep_probe)
    cargo "${args[@]}"
    SCHUR_TIME=1 taskset -c "${CPU:-3}" cargo "${args[@]}" -- --ignored --nocapture >"target/coordinates-$build.txt"
    cp "target/coordinates-$build.txt" "$dir/results/coordinates-$build.txt"
done
python3 "$dir/replay_coordinates.py"
