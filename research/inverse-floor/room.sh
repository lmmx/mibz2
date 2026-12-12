#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
d=../../target
g++ -std=c++20 -O3 -Wall -Wextra -Werror -pedantic -mavx2 -mbmi2 -mpopcnt room.cpp -o "$d/room"
"$d/room" ../../corpora/wikidata.bz2 "$d/floor/"{phase,masks,room}.bin >room.tsv 2>room.log
sha256sum "$d/floor/room.bin" >>room.log
