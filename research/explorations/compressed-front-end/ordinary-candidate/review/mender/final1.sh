#!/bin/bash
# the frozen tree: the crate's suite in three builds, exactness, builds of other kinds, closed pages
cd /home/user/mibz2; T=target/cfe-text; M=$T/m; E=target/cfe-wt4/research/explorations/compressed-front-end; export JOIN_BUILD=$PWD/$T/b/join; R="python3 $E/join/tests/run.py"
( cd $T/tree; export CARGO_TARGET_DIR=/home/user/mibz2/$T/b/t
  echo "== the whole suite"; cargo test --offline --release -j 2 --no-fail-fast 2>&1 | grep -E "^test result|^test .* FAILED|^error|Running|Doc-tests"
  echo "== no default features"; cargo test --offline --release -j 2 --no-default-features --lib 2>&1 | grep -E "^test result|^test .* FAILED|^error"
  echo "== the features before these"; cargo test --offline --release -j 2 --no-default-features --features out-scratch-flat,par-fused --lib 2>&1 | grep -E "^test result|^test .* FAILED|^error" ) > $M/suite.txt 2>&1
rm -rf $T/b/t
$R build ours $PWD/$T/tree > $M/exact.txt 2>&1; rm -rf $T/b/join/compare
bash $M/exact.sh >> $M/exact.txt 2>&1
F="$(ls $T/b/join/in/*-[1-4].bz2 $T/b/orders/files/order-2-*.bz2) $(find target/cfe-fused/mem/made target/cfe-text/a-answers/in target/cfe-text/a-answers/h -name '*.bz2')"
echo "== frame pointers, then opt-level 0" >> $M/exact.txt
RUSTFLAGS="-C force-frame-pointers=yes" $R build fp $PWD/$T/tree >> $M/exact.txt 2>&1; rm -rf $T/b/join/compare; $R whole stock fp 1,4 $F >> $M/exact.txt 2>&1
CARGO_PROFILE_RELEASE_OPT_LEVEL=0 $R build o0 $PWD/$T/tree >> $M/exact.txt 2>&1; rm -rf $T/b/join/compare; $R whole stock o0 1,4 $F >> $M/exact.txt 2>&1
echo "== closed pages" >> $M/exact.txt
for n in stock ours; do t=$PWD/$T/tree; [ $n = stock ] && t=/home/user/mibz2/target/cfe-rc1/stock; c=$T/b/guard/$n; mkdir -p $c/src; cp $E/fused/tests/guard.rs $c/src/main.rs
  printf '[package]\nname = "guard"\nversion = "0.0.0"\nedition = "2021"\n[dependencies]\nmibz2 = { path = "%s" }\n[workspace]\n' $t > $c/Cargo.toml
  (cd $c && CARGO_TARGET_DIR=/home/user/mibz2/$T/b/guard/t cargo build --release -q --offline -j 2 2>&1 | grep ^error); cp $T/b/guard/t/release/guard $T/b/guard/$n.bin; rm -rf $T/b/guard/t; done
G="$(ls $T/b/join/in/*-[1-3].bz2 $T/b/orders/files/order-3-*.bz2 $T/b/orders/files/order-4-*.bz2) $(ls $T/a-answers/in/*.bz2 $T/a-answers/h/*.bz2 $T/a-memory/found/*.bz2)"
for at in end start; do for fill in 1 255; do for n in stock ours; do $T/b/guard/$n.bin $at $fill 2 7 6 $G > $T/b/guard/$n.txt 2> $T/b/guard/$n.err; echo "$n $at $fill: ended with $?, $(wc -l < $T/b/guard/$n.txt) lines" >> $M/exact.txt; done; cmp $T/b/guard/stock.txt $T/b/guard/ours.txt && echo "$at $fill: the same as shipped" >> $M/exact.txt; done; done
echo "all done" >> $M/exact.txt
