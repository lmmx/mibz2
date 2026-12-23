#!/usr/bin/env bash
set -euo pipefail
here=research/explorations/representation-programme
export RUSTUP_TOOLCHAIN=1.99.1
if [[ ${1:-} == --grid ]]; then
    out=${2:?output directory}
    cpu=$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')
    echo "Pinned logical CPU $cpu"
    corpus=corpora/wikidata.bz2
    blocks=research/cost-map/results/block-costs.tsv
    printf '%s  %s\n' \
      82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915 "$corpus" \
      a2e6ba3ed0952f82b91c20df1d41951c2d93dddc1a89245bdb96e98445a857cf "$blocks" \
      | sha256sum -c -
    rustc -V | grep '^rustc 1\.99\.1 '
    lscpu > "$out/lscpu.txt"
    bash "$here/stage.sh" "$out/build"
    export CARGO_TARGET_DIR="$out/build/target"
    unset CARGO_ENCODED_RUSTFLAGS
    for build in default jcc32; do
        export RUSTFLAGS=
        if [[ $build == jcc32 ]]; then
            export RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'
        fi
        cargo build --offline --locked --release --manifest-path "$out/build/Cargo.toml" \
            --bin constructor --features par-fused,worker-kernel-stack,retained-ranks
        exe="$CARGO_TARGET_DIR/release/constructor"
        sha256sum "$exe" > "$out/$build.sha256"
        taskset -c "$cpu" "$exe" "$corpus" "$blocks" measure \
            > "$out/$build.tsv" 2> "$out/$build.check"
        cat "$out/$build.check"
    done
    python3 "$here/score.py" "$out" | tee "$out/laws.json"
    exit
fi
root=target/representation-constructors-i9
mkdir -p "$root"
out="$root/run-$(date -u +%Y%m%dT%H%M%SZ)"
mkdir "$out"
exec 3>&1 4>&2
exec > >(tee -a "$out/console.log") 2>&1
logger=$!
finish() {
    rc=$?
    rm -rf "$out/build"
    echo "exit=$rc" > "$out/outcome.txt"
    exec 1>&3 2>&4
    wait "$logger" || rc=1
    bash bench/bundle.sh "$out" || rc=1
    exit "$rc"
}
trap finish EXIT
timeout -k 5s 570s bash "$here/i9.sh" --grid "$out"
