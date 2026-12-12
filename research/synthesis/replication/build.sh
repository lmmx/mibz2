#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d="$base/research/synthesis/replication"
w=${1:?absolute scratch path}
mkdir -p "$w"
rev=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
git cat-file -e "$rev^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$rev"
git -C "$base" diff --exit-code e5275876c83a0e3d7157a6d29cd988e7906657b8 "$rev" -- src
git -C "$base" archive "$rev" src research/inverse-floor | tar -xC "$w"
cd "$w"
flags=(--edition=2021 -C opt-level=3 -C codegen-units=1)
build(){
 local name=$1
 shift
 rustc "${flags[@]}" "$@" --cfg 'feature="pooled-division"' --crate-name mibz2 --crate-type rlib src/lib.rs -o "lib$name.rlib"
 rustc "${flags[@]}" "$d/../diagonal/bench.rs" --extern mibz2="lib$name.rlib" -o "$name"
}
case "${2:-both}" in
  both)
    build open
    build open_sk -C target-cpu=skylake
    python3 "$d/adapt.py"
    build audit --cfg audit
    build tour
    build tour_sk -C target-cpu=skylake
    ;;
  seams)
    python3 "$d/adapt.py" seams
    build seams_audit --cfg audit
    build edit
    build edit_sk -C target-cpu=skylake
    ;;
  serial)
    bash research/inverse-floor/build.sh paid
    ;;
  *) exit 1;;
esac
