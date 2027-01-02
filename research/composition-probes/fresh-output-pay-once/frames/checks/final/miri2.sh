S=/tmp/claude-0/s/453378708451/scratchpad; cd $S; D=$S/bench/miri2.done; rm -f $D; export CARGO_BUILD_JOBS=1 RUSTFLAGS="-C target-feature=+avx2,+bmi1,+bmi2,+lzcnt,+popcnt,+sse4.2,+pclmulqdq"
m(){ (cd $S/$1; MIRIFLAGS="$2" CARGO_TARGET_DIR=$S/tgt-m-$1 timeout 3000 cargo +nightly miri test --offline --lib -- $4 > $S/bench/m-$1.$3 2>&1; echo "$1 $3 $?" >> $D); }
m fq "-Zmiri-tree-borrows -Zmiri-strict-provenance" tb "miri_front_ranks miri_codes miri_a_frame miri_no_slab"
m fq "-Zmiri-strict-provenance" sb "miri_front_ranks miri_codes miri_a_frame miri_no_slab"
