#!/bin/bash
# Local inputs only. Requires git object bench-data at the pinned revision.
set -euo pipefail
out=$(realpath -m "$1")
cd "$(dirname "$0")"
mkdir "$out"
ref=21f17ee6f953542e4b5af5fb3642739f47c90245
root=$(git rev-parse --show-toplevel)
git -C "$root" archive "$ref" prefix windows | tar x -C "$out"
command -v lbzip2 >/dev/null
(cd "$root" && cargo build --locked --offline --release --example windows --example cut)
python3 "$root/bench/wikidata.py" build "$root/bench/wikidata.json" "$out/windows/wikidata-20261019" "$root/target/release/examples/windows" "$out/x1.bz2"
cat "$out"/x1.bz2 "$out"/x1.bz2 "$out"/x1.bz2 "$out"/x1.bz2 > "$out/x4.bz2"
cat "$out"/prefix/wikidata-20261214/c*.bin > "$out/all.bin"
"$root/target/release/examples/cut" "$out/all.bin" "$out/d1200.bz2" 1200
python3 inputs.py "$out" compact
python3 ladder.py "$out"
python3 extra.py "$out"
python3 held.py "$out"
python3 guards.py "$out"
python3 fixtures.py "$out" x1 x4 d1200 h06 alerts trail boundary pattern text runs random records onebyte events lead decoy mixed stair > "$out/manifest.json"
python3 - "$out/manifest.json" <<'PY'
import json,sys
if json.load(open(sys.argv[1]))!=json.load(open("manifest.json")):
    sys.exit("fixture digest mismatch")
PY
