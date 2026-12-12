#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
flags=(-std=c++20 -Wall -Wextra -Werror -pedantic -O3 -mpopcnt -mbmi2)
g++ "${flags[@]}" tolls.cpp -o "$d/tolls"
"$d/tolls" "$d/floor/densecut.bin" toll_cuts.tsv >tolls.tsv 2>tolls.log
g++ "${flags[@]}" tolls_test.cpp -o "$d/tolls-test"
"$d/tolls-test" >tolls_test.log
