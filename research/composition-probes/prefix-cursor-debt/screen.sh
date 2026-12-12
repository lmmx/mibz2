#!/usr/bin/env bash
set -euo pipefail
P=research/composition-probes/prefix-cursor-debt
D=target/prefix-cursor-debt
git diff --exit-code 6bb68a833 -- src
g++ -Wall -Wextra -Werror -std=c++17 -O3 -march=native "$P/screen.cpp" -o "$D/screen"
flags=(--edition=2021 -Copt-level=3 -Ctarget-cpu=native -Ccodegen-units=1 -Cembed-bitcode=yes)
rustc "${flags[@]}" --crate-type rlib --crate-name mibz2 src/lib.rs -o "$D/libclean.rlib" --emit=link
rustc "${flags[@]}" -Clto=fat --extern mibz2="$D/libclean.rlib" "$P/scan.rs" -o "$D/scan"
