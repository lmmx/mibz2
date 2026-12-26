#!/bin/sh
# usage: compare.sh DAMAGED : the Huffman stage of every block of the corpora, and of DAMAGED damaged copies of each, by the
# decoder as shipped and by the one with the new builder (`make.py`, then `cargo build --release --example digest --example made
# --example stage` in both copies with CARGO_TARGET_DIR=target/cfe-tables/build-head and build-inplace)
cd "$(dirname "$0")/../../../../.." || exit
D=target/cfe-tables; mkdir -p $D/lists
for f in ${FILES:-wikidata other/text other/cargo other/records other/random other/runs}; do
  l=$D/lists/$(basename $f)
  [ -s $l ] || target/cfe/release/blocks corpora/$f.bz2 > $l
  level=$(head -1 $l | cut -d' ' -f2)
  for b in head inplace; do
    $D/build-$b/release/examples/digest corpora/$f.bz2 $level $1 $(cut -d' ' -f3 $l) > $l.$b &
  done
  wait
  if cmp -s $l.head $l.inplace; then echo "$f: the same. $(tail -1 $l.head)"; else echo "$f: DIFFERENT"; fi
done
