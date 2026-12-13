#!/bin/bash
# Run here, pass a new disposable directory and the reference path.
set -eu
out="$1"
ref="${2:-../reference}"
mkdir "$out"
flags=(--edition=2021 -Copt-level=3 -Ctarget-cpu=skylake -Ccodegen-units=1 -Cembed-bitcode=yes)
python3 tile_build.py "$ref" "$out"
rustc "${flags[@]}" --crate-type rlib --crate-name clean "$ref/src/lib.rs" -o "$out/libclean.rlib"
rustc "${flags[@]}" -Awarnings --crate-type rlib --crate-name masks "$out/source/lib.rs" -o "$out/libmasks.rlib"
g++ -std=c++20 -march=skylake -DNDEBUG -O3 -c "${3}_ffi.cpp" -o "$out/issue.o"
rustc "${flags[@]}" -Clto=fat --extern clean="$out/libclean.rlib" --extern masks="$out/libmasks.rlib" -Clink-arg="$out/issue.o" -lstdc++ tile_driver.rs -o "$out/driver"
