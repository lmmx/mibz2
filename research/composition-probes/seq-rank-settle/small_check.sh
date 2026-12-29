#!/usr/bin/env bash
# Check the new data and external producer separately from the timed processes.
set -euo pipefail
work=$(cd "$1" && pwd)
out=$(mktemp -d "$work/check-XXXXXXXX")
trap 'rm -rf -- "$out"' EXIT
python3 - "$work/input" "$out" <<'PY'
import bz2,hashlib,sys
from pathlib import Path
inputs,out=map(Path,sys.argv[1:])
plain=bz2.decompress((inputs/'b2.bz2').read_bytes())
assert hashlib.sha256(plain).hexdigest()=='3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf'
for level in (2,9):
    sample=bz2.compress(plain[:level*100000-1000],level)
    (out/f'mut{level}.bz2').write_bytes(sample)
PY
for name in b2 wikidata text; do
    input="$work/input/$name.bz2"
    bzip2 -dc "$input" > "$out/want"
    for layout in default jcc; do
        for v in base lazy upstream; do
            "$work/$v-$layout/release/examples/owned_check" "$input" "$out/want" > /dev/null
        done
        echo "$layout $name exact B P U"
    done
done
for level in 2 9; do
    for layout in default jcc; do
        for v in base lazy upstream; do
            "$work/$v-$layout/release/examples/owned_check" "$out/mut$level.bz2" mutate > "$out/$v"
        done
        cmp "$out/base" "$out/lazy"
        cmp "$out/base" "$out/upstream"
        echo "$layout level $level 1024 edits and source fault matched B P U $(sha256sum "$out/base" | cut -d' ' -f1)"
    done
done
