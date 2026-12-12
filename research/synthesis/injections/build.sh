#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/injections"
w=${1:?fresh archive path}
mkdir -p "$w"
git -C "$base" archive e5275876c83a0e3d7157a6d29cd988e7906657b8 src | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1)
compile(){
 local name=$1
 shift
 rustc "${flags[@]}" "$@" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o libmibz2.rlib
 rustc "${flags[@]}" "$d/../diagonal/bench.rs" --extern mibz2=libmibz2.rlib -o "$name"
}
if [ ! -x open ]; then compile open; fi
case "${2:-both}" in
  both) python3 "$d/patch.py"; compile audit --cfg audit;compile sequential --cfg sequential;compile masked ;;
  sequential) python3 "$d/patch.py";compile sequential --cfg sequential ;;
  masked) python3 "$d/patch.py";compile masked ;;
  combined) python3 "$d/patch.py" seams; compile audit --cfg audit --cfg sequential;compile combined --cfg sequential ;;
  *) exit 1;;
esac
