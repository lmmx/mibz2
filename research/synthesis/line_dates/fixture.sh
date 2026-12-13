#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch};d=${2:?fixtures}
base=$(git rev-parse --show-toplevel)
mkdir -p "$w"
for ref in 0980f0681b518ba9a20cc73f819ab7edb46f0932 97e537db228dbafdcd10e7d9c0d8f90bfc418cb2;do git -C "$base" rev-parse "$ref";done
git -C "$base" archive 97e537db228dbafdcd10e7d9c0d8f90bfc418cb2 research/inverse-floor |tar -xf - -C "$w"
git -C "$base" show 0980f0681b518ba9a20cc73f819ab7edb46f0932:research/composition-probes/copy-levels/marked.cpp > "$w/marked.cpp"
g++ -std=c++20 -O3 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic \
    -I "$w/research/inverse-floor" "$w/marked.cpp" -o "$w/marked"
"$w/marked" "$d/wiki.bz2" > "$w/marked.txt"
echo "9cb37fe00466b2989c375d6e02e9de14c21b8114c0598df3486866e45788f891  $w/marked.txt" |sha256sum -c -
