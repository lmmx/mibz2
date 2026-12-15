#!/bin/bash
# build.sh OUT REF : OUT a new disposable directory, REF a checkout of
# b292a2add4cf6718ae054369fb510fead4fc6c84. Run from this directory.
set -eu
out="$1"
ref="$2"
tile=../../foundations/tile
mkdir "$out"
flags=(--edition=2021 -Copt-level=3 -Ctarget-cpu=skylake -Ccodegen-units=1 -Cembed-bitcode=yes)
python3 -B through_build.py "$ref" "$out"
rustc "${flags[@]}" --crate-type rlib --crate-name clean "$ref/src/lib.rs" -o "$out/libclean.rlib"
rustc "${flags[@]}" -Awarnings --crate-type rlib --crate-name masks "$out/source/lib.rs" -o "$out/libmasks.rlib"
g++ -std=c++20 -march=skylake -DNDEBUG -O3 -I"$tile" -c through_ffi.cpp -o "$out/through.o"
rustc "${flags[@]}" -Clto=fat --extern clean="$out/libclean.rlib" --extern masks="$out/libmasks.rlib" -Clink-arg="$out/through.o" -lstdc++ through_driver.rs -o "$out/driver"
