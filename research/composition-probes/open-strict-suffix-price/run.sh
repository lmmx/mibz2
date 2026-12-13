#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(git -C "$here" rev-parse --show-toplevel)
windows=$(realpath "$1")
out=$(realpath -m "$2")
build=$(realpath -m "${3:-$root/target/suffix-trace}")
mkdir -p "$out"
python3 - "$root/bench/wikidata.json" "$windows" "$out" <<'PY'
import hashlib, json, sys
from pathlib import Path
spec, windows, out = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
rows = []
for w in json.loads(spec.read_text())['windows']:
    data = (windows / (w['name'] + '.bin')).read_bytes()
    digest = hashlib.sha256(data).hexdigest()
    assert digest == w['sha256']
    rows.append(dict(name=w['name'], sha256=digest, bytes=len(data)))
(out / 'inputs.json').write_text(json.dumps(rows, indent=2) + '\n')
PY
python3 "$here/prepare.py" "$build"
rustc +1.99.1 -Vv > "$out/rustc.txt"
cargo +1.99.1 build --release --manifest-path "$build/Cargo.toml" --example suffix_trace
"$build/target/release/examples/suffix_trace" "$windows"/w*.bin > "$out/trace.tsv" 2> "$out/run.log"
python3 "$here/summarize.py" "$out/trace.tsv" > "$out/summary.json"
rustc +1.99.1 --test -A dead_code "$here/trace.rs" -o "$build/trace-tests"
"$build/trace-tests" > "$out/tracer-tests.log"
