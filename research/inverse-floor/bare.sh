#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt bare.cpp -o "$d/bare"
"$d/bare" "$d/floor/"{room,phase,bare}.bin >bare.tsv 2>bare.log
sha256sum "$d/floor/bare.bin" >>bare.log
