#!/usr/bin/env bash
# Prepare the compatibility test alone, outside the repository, from the two standard inputs.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(cd "$1" && pwd)
input=$(cd "$2" && pwd)
unset RUSTFLAGS
mkdir "$work/input"
for name in wikidata text; do ln -s "$input/$name.bz2" "$work/input/"; done
python3 -B "$here/upstream.py" "$work"
for v in base lazy; do
    bash "$here/build.sh" "$work" "$v"
done
for v in base lazy upstream; do
    cp "$here"/{owned_check,seqcat}.rs "$work/$v/examples/"
    for layout in default jcc; do
        (
            cd "$work/$v"
            if [[ $layout == jcc ]]; then export RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
            CARGO_TARGET_DIR="$work/$v-$layout" cargo build --locked --release -j2 \
                --example seqprobe --example owned_check --example seqcat >&2
        )
    done
done
python3 -B "$here/machine.py" "$work" lazy upstream
