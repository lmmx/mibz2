#!/usr/bin/env bash
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
inc=$PWD/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
w=$(realpath "${1:?absolute scratch path prepared by diagonal/replay.sh}")
cd research/synthesis/primitive
python3 -B check.py >"$w/selector.txt"
cmp checks.txt "$w/selector.txt"
g++ -O3 -std=c++17 -Wall -Wextra -Werror -I"$inc" value.cpp -o "$w/value"
f=$(mktemp -d "$w/family.XXXXXX")
python3 -B - "$f" <<'PY'
from selector import Design, BANKS, tape
from pathlib import Path
import sys
for k in [3,8,13]:
    d=Design(1<<(k-1));b=[tape(k)]*6
    for i,(p,q) in enumerate(BANKS):
        v=d.build(b,(p,q,i*(d.m-1)//11))
        (Path(sys.argv[1])/('%02d-%02d.L'%(k,i))).write_bytes(v)
PY
"$w/value" --family "$f"/*.L 2>"$f/family.log"
cmp family.log "$f/family.log"
"$w/value" "$w/blocks" >"$w/value.csv" 2>"$w/value.log"
cmp value.csv "$w/value.csv"
cmp value.log "$w/value.log"
