#!/usr/bin/env bash
set -euo pipefail
base=$(git rev-parse --show-toplevel)
d=$base/research/synthesis/letter_queue
w=${1:?absolute scratch path}
src=${2:?path to published clock directory}
rev=a93a3c257086fa3bbe7f82fa9e6fbbc6900f543c
tour=12d5507aaeedc349670b2d10fdbaa901b0cfa8a0
r=research/composition-probes/sentinel-tour-paid
for x in "$rev" "$tour";do git cat-file -e "$x^{commit}" 2>/dev/null || git fetch -q --no-tags origin "$x";done
mkdir -p "$w"
git -C "$base" archive "$rev" src "$r/driver.rs"|tar -xC "$w"
git -C "$base" archive "$tour" research/inverse-floor/order.rs research/inverse-floor/view.rs |tar -xC "$w"
cd "$w"
flags=(--edition=2021 -Copt-level=3 -Ccodegen-units=1 -Cembed-bitcode=yes -Cdebuginfo=line-tables-only -Aunused -Aprivate_interfaces)
python3 "$d/../reader/patch.py" tour
python3 "$d/adapt.py" "$src"
g++ -std=c++20 -O3 -DNDEBUG -march=skylake -I. -I"$src" -c "$d/ticket.cpp" -o ticket.o
name=${3:-letter}
extra=()
if [ "$name" = audit ];then extra+=(--cfg tell);fi
rustc "${flags[@]}" "${extra[@]}" --crate-type=rlib --crate-name=mibz2 src/lib.rs -o "lib$name.rlib"
rustc "${flags[@]}" -Clto=fat --extern "mibz2=lib$name.rlib" -Clink-arg="$PWD/ticket.o" -lstdc++ "$r/driver.rs" -o "$name"
