#!/bin/bash
set -eu
cd "$(dirname "$0")"
for mode in train test c00 c07; do
  input=../../../corpora/wikidata.bz2
  if [[ $mode == c* ]]; then input="${DISTINCT:?}/$mode.bin"; fi
  ../../../target/census-crossing "$input" "$mode" "$@" > "${1:+$1-}$mode.csv"
done
