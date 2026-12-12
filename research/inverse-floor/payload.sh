#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
id="${1:?basename}"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic "$id.cpp" -o "../../target/$id"
"../../target/$id" "../../corpora/wikidata.bz2" >"$id.tsv" 2>"$id.log"
