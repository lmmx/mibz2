#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
w=${1:?directory with first_hit build}
g++ -std=c++20 -O3 -DNDEBUG -march=skylake -c compare.cpp -o "$w/action.o"
flags=(--edition=2021 -Copt-level=3 -Ctarget-cpu=skylake -Ccodegen-units=1 -Cembed-bitcode=yes)
sed -e 's/build_ns walk_ns alphabet_ns/design_ns construct_ns scan_ns/' -e 's/receipts runs hash/receipts cuts hash/' ../first_hit/trial.rs > "$w/action.rs"
rustc "${flags[@]}" -Clto=fat --extern clean="$w/build/libclean.rlib" --extern masks="$w/build/libmasks.rlib" -Clink-arg="$w/action.o" -lstdc++ "$w/action.rs" -o "$w/action"
