#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch}
base=$(git rev-parse --show-toplevel)
rev=a4884489bb3b29f1da50821b30ebad3bbd73af7d
git -C "$base" cat-file -e "$rev^{commit}" 2>/dev/null || git -C "$base" fetch -q --no-tags origin "$rev"
mkdir -p "$w"
git -C "$base" archive "$rev" research/inverse-floor |tar -xC "$w"
p="$w/research/inverse-floor"
python3 adapt.py "$p"
for name in "${@:2}";do
 g++ -O3 -std=c++20 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic -I"$p" "$name.cpp" -o "$w/$name"
done
