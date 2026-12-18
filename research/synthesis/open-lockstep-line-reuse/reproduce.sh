#!/usr/bin/env bash
set -euo pipefail
root=$(git rev-parse --show-toplevel)
cd "$root"
windows=${1:?usage: reproduce.sh WINDOWS_DIR OUTPUT_DIR}
out=${2:?usage: reproduce.sh WINDOWS_DIR OUTPUT_DIR}
mkdir -p "$out"
python3 - "$windows" <<'PY'
import hashlib
import json
import sys
from pathlib import Path
spec = json.loads(Path('bench/wikidata.json').read_text())
for item in spec['windows']:
    path = Path(sys.argv[1]) / (item['name'] + '.bin')
    assert hashlib.sha256(path.read_bytes()).hexdigest() == item['sha256'], path
print('12 pinned input windows verified')
PY
probe=research/synthesis/open-lockstep-line-reuse
include=docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
build=$(mktemp -d)
trap 'rm -rf "$build"' EXIT
g++ -O2 -std=c++17 -Wall -Wextra -Werror -I "$include" "$probe/check.cpp" -o "$build/check"
"$build/check" > "$out/check.txt"
g++ -O2 -std=c++17 -Wall -Wextra -Werror -I "$include" "$probe/census.cpp" -o "$build/census"
for offset in 0 15; do
    "$build/census" "$offset" "$windows"/w*.bin > "$out/offset-$offset.csv"
    python3 "$probe/summarise.py" "$out/offset-$offset.csv" > "$out/offset-$offset-summary.json"
done

"$build/census" 0 --source-control "$windows"/w*.bin > "$out/source-control.csv"
python3 "$probe/summarise.py" "$out/source-control.csv" > "$out/source-control-summary.json"
