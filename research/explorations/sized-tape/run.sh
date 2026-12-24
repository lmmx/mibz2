#!/usr/bin/env bash
# From a clean checkout: ./run.sh [setup|inputs|check|screen]...  (default: all). Everything goes to work/.
# Needs git, rustup, python3 and lbzip2. The overlay is applied to a copy of v0.5.35; src/ is not touched.
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
repo=$(git rev-parse --show-toplevel)
mkdir -p work
T=$here/work/target
bin() { echo "$T$1/release/sized-tape"; }

setup() {
    if [ ! -e work/mibz2-v0.5.35 ]; then
        mkdir work/mibz2-v0.5.35
        git -C "$repo" archive de62367f42d7912b58bc93cbffe32e556aa2a11a | tar x -C work/mibz2-v0.5.35
        patch -s -p1 -d work/mibz2-v0.5.35 < ../blood-induction/capture.patch
        patch -s -p1 -d work/mibz2-v0.5.35 < overlay.patch
        # the module is this directory's kernel; its forbid(unsafe_code) line must head a crate or file
        cp src/kernel.rs work/mibz2-v0.5.35/src/open/endpoint/out_scratch_flat/sized.rs
    fi
    CARGO_TARGET_DIR=$T cargo build --release
    RUSTFLAGS="-C llvm-args=-align-all-nofallthru-blocks=5" CARGO_TARGET_DIR=${T}32 cargo build --release
}

inputs() {
    git -C "$repo" fetch -q origin bench-data
    (cd "$repo" && CARGO_TARGET_DIR=$T cargo build --release --example windows)
    for c in c02 c05; do
        mkdir -p work/$c
        git -C "$repo" show FETCH_HEAD:prefix/wikidata-20261214/$c.bin > work/$c/full.bin
        head -c 8388608 work/$c/full.bin > work/f$c.bin
        rm work/$c/full.bin
        "$T/release/examples/windows" work/$c work/f$c.bin
        MIBZ2_CAPTURE=$here/work/$c.cap "$T/release/capture" work/$c/f$c.blocks.bz2
    done
    sha256sum -c <<'S'
40c802dfe9effe250ae2e463589a1e075023428d706951653e6c2a242c9a5aae  work/c02.cap
4dc6410b3b9cea5bbb9e116e153c3dff49747c18cd07793b38f55b3e0f937367  work/c05.cap
S
}

check() {
    for b in "" 32; do
        for c in c02 c05; do "$(bin "$b")" verify work/$c.cap; done
        "$(bin "$b")" fuzz 2000
    done
}

screen() {
    mkdir -p work/results
    for b in "" 32; do
        for c in c02 c05; do
            local n=$c-${b:-default}
            "$(bin "$b")" time work/$c.cap 41 work/results/kernel-$n.tsv
            "$(bin "$b")" insitu work/$c/f$c.blocks.bz2 25 1 work/results/insitu-$n-1t.tsv
            "$(bin "$b")" insitu work/$c/f$c.blocks.bz2 41 4 work/results/insitu-$n-4t.tsv
        done
    done
    python3 score.py work/results
}

for stage in "${@:-all}"; do
    case $stage in
        all) setup; inputs; check; screen ;;
        setup | inputs | check | screen) $stage ;;
        *) sed -n 2,3p "$0"; exit 2 ;;
    esac
done
