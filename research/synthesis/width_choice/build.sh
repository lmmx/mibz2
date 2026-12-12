#!/usr/bin/env bash
set -euo pipefail
w=${1:?scratch}
base=$(git rev-parse --show-toplevel)
rev=064d00580471f5721c53e1e852607693d383d741
git -C "$base" cat-file -e "$rev^{commit}" 2>/dev/null || git -C "$base" fetch -q --no-tags origin "$rev"
mkdir -p "$w"
git -C "$base" archive "$rev" research/inverse-floor |tar -xC "$w"
p="$w/research/inverse-floor"
python3 adapt.py "$p"
g++ -O3 -std=c++20 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic -I"$p" verify.cpp -o "$w/verify"
