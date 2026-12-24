#!/usr/bin/env bash
# The whole comparison from a clean checkout: ./run.sh [setup|inputs|check|time|count|mutants]...  (default: all)
# Needs git, curl, clang 16 or later, rustup, python3 and lbzip2; `count` needs valgrind. Everything goes to work/.
set -euo pipefail
cd "$(dirname "$0")"
here=$PWD
repo=$(git rev-parse --show-toplevel)
mkdir -p work
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$here/work/target}
exe=$CARGO_TARGET_DIR/release/blood-induction

setup() {
    local a=blood-0.0.21-linux-x86_64.tar.gz
    if [ ! -e work/toolchain ]; then
        curl -fsSL -o work/$a https://github.com/anomalyco/blood/releases/download/v0.0.21/$a
        echo "d04da5052614a835d88a8b8f8e6a49d1a0351bdb8d20b0428f71d397247ab53c  work/$a" | sha256sum -c
        mkdir work/toolchain
        tar xzf work/$a -C work/toolchain
        # the compiler may sit in one top-level directory
        [ -x work/toolchain/blood ] || { mv work/toolchain work/t; mv work/t/* work/toolchain; rmdir work/t; }
    fi
    if [ ! -e work/mibz2-v0.5.35 ]; then
        mkdir work/mibz2-v0.5.35
        git -C "$repo" archive de62367f42d7912b58bc93cbffe32e556aa2a11a | tar x -C work/mibz2-v0.5.35
        patch -s -p1 -d work/mibz2-v0.5.35 < capture.patch
    fi
    ./build.sh
}

inputs() {
    git -C "$repo" fetch -q origin bench-data
    mkdir -p work/w work/hw
    for i in 00 01 02 03 04 05 06 07 08 09 10 11; do
        git -C "$repo" show FETCH_HEAD:windows/wikidata-20261019/w$i.bin > work/w/w$i.bin
    done
    git -C "$repo" show FETCH_HEAD:prefix/wikidata-20261214/c07.bin > work/w/c07.bin
    head -c 8388608 work/w/c07.bin > work/w/h07.bin
    (cd "$repo" && cargo build --release --example windows)
    local windows=$CARGO_TARGET_DIR/release/examples/windows
    (cd "$repo" && python3 bench/wikidata.py build bench/wikidata.json "$here/work/w" "$windows" "$here/work/wikidata.bz2")
    "$windows" work/hw work/w/h07.bin
    rm -f work/dev.cap work/held.cap
    MIBZ2_CAPTURE=$here/work/dev.cap "$CARGO_TARGET_DIR/release/capture" work/wikidata.bz2
    MIBZ2_CAPTURE=$here/work/held.cap "$CARGO_TARGET_DIR/release/capture" work/hw/h07.blocks.bz2
    sha256sum -c <<'S'
53807d4e404c67b1b06c9daaf5acfe1af8c3aa671690fec2209536880e60ea6c  work/dev.cap
55c3d12a9a2a6e0cfd28ffde1d7f3fb0f86fd66e0dcaa760746474500707f2b6  work/held.cap
S
}

check() {
    "$exe" verify work/dev.cap & "$exe" verify work/held.cap & "$exe" fuzz 2000 & wait -n; wait -n; wait -n
}

time_held() {
    for p in 1 2 3; do "$exe" time work/held.cap 41 work/held-$p.tsv; done
    python3 score.py work/held-{1,2,3}.tsv
}

count() { python3 count.py "$exe" work/dev.cap; }
mutants() { python3 mutants.py work/held.cap; }

for stage in "${@:-all}"; do
    case $stage in
        all) setup; inputs; check; time_held; count; mutants ;;
        time) time_held ;;
        setup | inputs | check | count | mutants) $stage ;;
        *) sed -n 2,3p "$0"; exit 2 ;;
    esac
done
