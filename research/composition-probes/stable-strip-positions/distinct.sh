#!/usr/bin/env bash
# Separate dated prefix. Repack whole blocks only, check all decoder oracles.
set -eu
W=$(realpath "$1")
pin=21f17ee6f953542e4b5af5fb3642739f47c90245
git show "$pin":prefix/wikidata-20261214/c06.bin > "$W/c06full.bin"
python3 - "$W/c06full.bin" <<'PY'
import hashlib, json, sys
row = json.load(open("bench/wikidata-distinct.json"))["chunks"][6]
assert row["name"] == "c06"
assert row["sha256"] == hashlib.sha256(open(sys.argv[1],"rb").read()).hexdigest()
PY
head -c 12582912 "$W/c06full.bin" > "$W/h06.bin"
"$W/build/tools/release/examples/windows" "$W" "$W/h06.bin"
cp "$W/h06.blocks.bz2" "$W/h06.bz2"
bzip2 -dc "$W/h06.bz2" > "$W/h06.raw"
(cd "$W" && sha256sum c06full.bin h06.bin h06.bz2 h06.raw)
