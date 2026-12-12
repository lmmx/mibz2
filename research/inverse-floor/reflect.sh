#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -fopenmp -mavx2 -mbmi2 -mpopcnt reflect.cpp -o "$d/reflect"
"$d/reflect" "$d/floor/"{phase,masks}.bin "${1:-3}" >reflect.tsv 2>reflect.log
sha256sum "$d/floor/masks.bin" >>reflect.log
