#!/usr/bin/env bash
# Build each patched release worktree with `pm` and count on the pinned Wikidata file.
set -uo pipefail
W=/home/user/mibz2/corpora/wikidata.bz2
OUT=/home/user/pm-counts
for t in "$@"; do
  cd /home/user/wt/$t || continue
  echo "== $t $(git rev-parse HEAD)" >> $OUT/build.log
  cargo build --release --features pm --example pm_count >> $OUT/build.log 2>&1 || { echo "BUILD FAIL $t" >> $OUT/build.log; continue; }
  ks="cells lazy"; [ -f src/open.rs ] && ks="cells lazy ocells"
  for k in $ks; do ./target/release/examples/pm_count $W $k > $OUT/$t.$k.tsv 2>> $OUT/$t.sha.txt; done
  for T in 1 2 4; do ./target/release/examples/pm_count $W prod $T 2>> $OUT/$t.sha.txt; done
  rustc --version > $OUT/$t.toolchain.txt; git rev-parse HEAD >> $OUT/$t.toolchain.txt
done
echo ALLDONE >> $OUT/build.log
