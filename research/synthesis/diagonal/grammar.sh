#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/diagonal"
w=${1:?fresh archive path}
mkdir -p "$w"
git -C "$base" archive e5275876c83a0e3d7157a6d29cd988e7906657b8 src | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1)
compile(){
 local name=$1
 shift
 rustc "${flags[@]}" "$@" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o libmibz2.rlib
 rustc "${flags[@]}" "$d/bench.rs" --extern mibz2=libmibz2.rlib -o "$name"
}
if [ ! -x open ]; then compile open; fi
arm=${2:-seams}
case "$arm" in seams|closed) ;; *) exit 1 ;; esac
python3 "$d/grammar.py" "$arm"
compile audit --cfg audit
compile "$arm"
