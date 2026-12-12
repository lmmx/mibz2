#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
src=$1
out=$2
ref=$3
mkdir "$out"
flags=(--edition=2021 -Copt-level=3 -Ctarget-cpu=skylake -Ccodegen-units=1 -Cembed-bitcode=yes)
python3 make.py "$src" "$out" "$ref"
rustc "${flags[@]}" --crate-type rlib --crate-name clean "$ref/src/lib.rs" -o "$out/libclean.rlib"
rustc "${flags[@]}" -Awarnings --crate-type rlib --crate-name masks "$out/source/lib.rs" -o "$out/libmasks.rlib"
g++ -std=c++20 -march=skylake -DNDEBUG -O3 -I"$src" -c compare.cpp -o "$out/issue.o"
rustc "${flags[@]}" -Clto=fat --extern clean="$out/libclean.rlib" --extern masks="$out/libmasks.rlib" -Clink-arg="$out/issue.o" -lstdc++ trial.rs -o "$out/driver"
