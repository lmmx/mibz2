S=/tmp/claude-0/s/453378708451/scratchpad; cd $S; D=bench/final2.done; rm -f $D
for a in fq fph dh dbh d; do (cd bench/$a; CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=$S/tgt-b-$a cargo build --release --offline > $S/bench/f2-$a.log 2>&1); echo "build $a $?" >> $D; done
suite(){ (cd $S/$1; CARGO_BUILD_JOBS=2 CARGO_TARGET_DIR=$S/tgt-u-$1 cargo test --release --offline --lib --no-run > $S/bench/u-$1.log 2>&1; J=$(grep -o "$S[^)]*" $S/bench/u-$1.log | tail -1); $J --test-threads=2 > $S/bench/u-$1.out 2>&1; echo "suite $1 $?" >> $S/$D); }
for t in fq q-dh q-fph w-d w-dbh; do suite $t; done
