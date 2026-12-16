#!/usr/bin/env bash
set -euo pipefail
dir=$(dirname "$0")
results=${BORROWED_RESULTS:-"$dir/data"}
set -C
t=target/borrowed-mask-tour
python3 - <<'PY'
import bz2
from pathlib import Path
t=Path("target/borrowed-mask-tour")
src=(t/"train.bz2").read_bytes()
d=bz2.BZ2Decompressor()
(t/"w00.raw").write_bytes(d.decompress(src))
(t/"w00.bz2").write_bytes(src[:-len(d.unused_data)])
PY
for arm; do
  valgrind --tool=callgrind --branch-sim=yes --callgrind-out-file="$t/$arm.cg" "$t/$arm/run" U serial "$t/w00.bz2" 1 "$t/w00.raw" >|"$t/$arm.stdout" 2>|"$t/$arm.err"
  grep -E '^(events|summary|totals):' "$t/$arm.cg" >"$results/$arm.ir"
done
