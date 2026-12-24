#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
corpus=$2
cd "$out/screen"
cp "$here/check.rs" examples/seqcheck.rs
for layout in default jcc; do
  (
    if [[ $layout == jcc ]]; then export RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
    CARGO_TARGET_DIR="$out/screen-$layout" cargo build --locked -j2 --release --example seqcheck
  ) &
  pids[$!]=$!
done
for p in "${pids[@]}"; do wait "$p"; done
for c in wikidata text records random runs onebyte pattern distinct; do
  bzip2 -dc "$corpus/$c.bz2" > "$out/want"
  for layout in default jcc; do
    "$out/screen-$layout/release/examples/seqcheck" "$corpus/$c.bz2" "$out/want"
  done
done
rm "$out/want"
python3 - "$corpus" "$out" <<'PY'
import bz2,sys,pathlib
d=bz2.BZ2Decompressor().decompress((pathlib.Path(sys.argv[1])/'wikidata.bz2').read_bytes(),max_length=899000)
(pathlib.Path(sys.argv[2])/'mut.bz2').write_bytes(bz2.compress(d))
PY
for layout in default jcc; do "$out/screen-$layout/release/examples/seqcheck" "$out/mut.bz2" mutate; done
