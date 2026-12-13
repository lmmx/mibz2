#!/usr/bin/env bash
# Local witness and independent checks. No workstation timing.
set -euo pipefail
p=research/composition-probes/deferred-placement
pin=eaa0193679f9d83b12a8ce5b03506c230e676258
mkdir -p target
w=$(mktemp -d target/d-bind-check.XXXXXXXX)
trap 'rm -rf "$w"' EXIT
input=corpora/wikidata.bz2
echo "82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915  $input" | sha256sum -c -
git archive "$pin" research/inverse-floor/replay-alt.cpp research/inverse-floor/alternatives.tsv 'research/inverse-floor/*.hpp' | tar --strip-components=2 -x -C "$w"
cut -f1,27 "$w/alternatives.tsv" | cmp - "$p/selections.tsv"
g++ -std=c++20 -O3 -Wall -Wextra -pedantic "$w/replay-alt.cpp" -o "$w/replay"
"$w/replay" "$input" "$w/alternatives.tsv" "$w/alt.bz2" > "$w/reordering.tsv"
git show "$pin:research/inverse-floor/reordering.tsv" | cmp - "$w/reordering.tsv"
echo "36b906f22da1eb63722d65b34c20126907a56d0bf548b7ea499bb89b7d7b7b19  $w/alt.bz2" | sha256sum -c -
python3 - "$input" "$w" <<'PY'
import bz2
import hashlib
from pathlib import Path
import sys
work = Path(sys.argv[2])
for src, dst, digest in (
    (Path(sys.argv[1]), "original", "3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf"),
    (work / "alt.bz2", "alternate", "cec04edc6833d029ff2b9f41420d74b60aa26897784be417dbd367450802dc33"),
):
    raw = bz2.decompress(src.read_bytes())
    if hashlib.sha256(raw).hexdigest() != digest:
        raise ValueError("raw digest")
    (work / dst).write_bytes(raw)
PY
cargo build --release --locked --lib --offline
rustc --edition 2021 -O --test "$p/fold.rs" -o "$w/fold"
"$w/fold"
rustc --edition 2021 -O --extern mibz2=target/release/libmibz2.rlib "$p/check.rs" -o "$w/proof"
"$w/proof" "$input" "$w/original" "$w/alternate" | cmp - "$p/check.txt"
echo "Both complete streams match"
