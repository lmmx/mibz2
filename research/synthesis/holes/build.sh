#!/usr/bin/env bash
set -euo pipefail
w=${1:?absolute scratch}
cd "$(dirname "$0")"
(cd ../defer; bash build.sh "$w")
p=$w/research/inverse-floor
python3 adapt.py "$p"
for name in "${@:2}";do
 g++ -O3 -std=c++20 -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic -I"$p" -I. "$name.cpp" -o "$w/$name"
done
