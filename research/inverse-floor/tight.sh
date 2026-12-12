#!/bin/bash
set -eu
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt shorten.cpp -o "$d/tight"
for v in tight saving;do
    "$d/tight" "$d/floor/"{room,phase,"$v"}.bin "$v" >"$v.tsv" 2>"$v.log"
    python3 -c "import shorten;shorten.check('$v')" |tee "$v.txt"
done
sha256sum "$d/floor/"{tight,saving}.bin >tight.hash
