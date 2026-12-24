#!/usr/bin/env bash
# CRC errors at the first and the second member. Test repeated access via both interfaces.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(cd "$1" && pwd)
out=$(mktemp -d "$work/verify-buf-XXXXXXXX")
trap 'rm -rf -- "$out"' EXIT
python3 - "$work/input/wikidata.bz2" "$out" <<'PY'
import bz2,hashlib,sys
from pathlib import Path
path,out=map(Path,sys.argv[1:])
src=path.read_bytes()
assert hashlib.sha256(src).hexdigest()=='82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915'
plain=bz2.BZ2Decompressor().decompress(src, max_length=899000)
for level in (2,9):
    sample=plain[:level*100000-1000]
    (out/str(level)).write_bytes(sample)
    (out/f'{level}.bz2').write_bytes(bz2.compress(sample,level))
PY
for layout in default jcc; do
    for v in base lazy upstream; do
        cp "$here/bufcheck.rs" "$work/$v/examples/bufcheck.rs"
        (
            cd "$work/$v"
            export RUSTFLAGS=''
            if [[ $layout == jcc ]]; then export RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
            CARGO_TARGET_DIR="$work/$v-$layout" cargo build --release --locked -j2 --example bufcheck >&2
        )
        for lvl in 2 9; do
            "$work/$v-$layout/release/examples/bufcheck" "$out/$lvl.bz2" "$out/$lvl"
        done >"$out/$v"
    done
    cmp "$out/base" "$out/lazy"
    cmp "$out/base" "$out/upstream"
    if [[ $layout == default ]]; then
        cp "$out/base" "$out/reference"
        cat "$out/base"
    fi
    cmp "$out/base" "$out/reference"
    echo "$layout 8 sticky CRC checks matched B P U"
done
