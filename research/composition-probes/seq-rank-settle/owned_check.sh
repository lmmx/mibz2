#!/bin/bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
corpus=$2
arm=${3:-owned}
for v in base "$arm"; do
  cp "$here/owned_check.rs" "$out/$v/examples/owned_check.rs"
  for layout in default jcc; do
    (
      cd "$out/$v"
      if [[ $layout == jcc ]]; then export RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'; fi
      CARGO_TARGET_DIR="$out/$v-$layout" cargo build --locked -j2 --release --example owned_check
    ) &
    pids[$!]=$!
  done
done
for p in "${pids[@]}"; do wait "$p"; done
python3 - "$corpus" "$out" <<'PY'
import bz2,sys,pathlib
c,o=map(pathlib.Path,sys.argv[1:])
def part(name):
    return bz2.BZ2Decompressor().decompress((c/(name+'.bz2')).read_bytes(),max_length=899000)
a,b=part('wikidata'),part('text')
(o/'mut.bz2').write_bytes(bz2.compress(a))
(o/'mixed.bz2').write_bytes(b''.join(map(bz2.compress,[a,b,b'z'*1000000,a])))
PY
for layout in default jcc; do
    for v in base "$arm"; do
        "$out/$v-$layout/release/examples/owned_check" "$out/mut.bz2" mutate >"$out/$v.stream"
    done
    cmp "$out/base.stream" "$out/$arm.stream"
    echo "$layout: 1024 edits and source fault match"
    sha256sum "$out/$arm.stream"
    rm "$out/base.stream" "$out/$arm.stream"
done
for c in "$out"/mixed.bz2 "$corpus"/{wikidata,text,runs,records,random,onebyte,pattern,distinct}.bz2; do
    bzip2 -dc "$c" > "$out/want"
    for layout in default jcc; do
        "$out/$arm-$layout/release/examples/owned_check" "$c" "$out/want"
    done
done
rm "$out/want"
