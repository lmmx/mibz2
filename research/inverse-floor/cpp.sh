#!/bin/bash
set -eu
cd "$(dirname "$0")"
for f in "$@";do
    g++ -std=c++20 -O3 -Wall -Wextra -pedantic -mbmi2 "$f.cpp" -o "../../target/$f"
    "../../target/$f" ../../target/floor/{runs,truth}.bin >"$f.tsv" 2>"$f.log"
done
