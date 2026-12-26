#!/bin/sh
# usage: compare-made.sh N SEED... : N blocks a seed that `made.rs` writes, through both decoders (built as `compare.sh` says, with `--example made`)
cd "$(dirname "$0")/../../../../.." || exit
D=target/cfe-tables; mkdir -p $D/lists
N=$1; shift
for s in "$@"; do
  for b in head inplace; do $D/build-$b/release/examples/made $s $N > $D/lists/made-$s.$b & done
  wait
  if cmp -s $D/lists/made-$s.head $D/lists/made-$s.inplace; then echo "seed $s: the same. $(tail -1 $D/lists/made-$s.head)"; else echo "seed $s: DIFFERENT"; fi
done
