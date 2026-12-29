#!/usr/bin/env bash
set -euo pipefail
p=research/composition-probes/open-one-side
w=target/open-one-side
d=$w/source
pin=b48edda38aa1e0ad51d221862831153ac2708dcf
data=21f17ee6f953542e4b5af5fb3642739f47c90245
git cat-file -e "$data^{commit}" 2>/dev/null || git fetch --no-tags origin "$data"
mkdir -p "$d"
git archive "$pin" Cargo.toml Cargo.lock src benches examples tests | tar xf - -C "$d"
python3 "$p/stage.py" "$d"
python3 - "$data" "$w" <<'PY'
from pathlib import Path
import hashlib, json, subprocess, sys
spec=json.loads(Path("bench/wikidata-distinct.json").read_text())
with (Path(sys.argv[2])/"prefix").open("wb") as f:
    for c in spec["chunks"][:3]:
        data=subprocess.check_output(["git","show",sys.argv[1]+":"+spec["chunks_dir"]+"/"+c["name"]+".bin"])
        assert hashlib.sha256(data).hexdigest()==c["sha256"]
        f.write(data)
PY
RUSTFLAGS="-C target-cpu=x86-64 -C target-feature=+avx2" cargo build --release --locked \
    --manifest-path "$d/Cargo.toml" --bin slice --bin trace
