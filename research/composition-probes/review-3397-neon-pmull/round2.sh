#!/bin/bash
S=/tmp/claude-0/s/678931051684/scratchpad
export CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc
# (a) baseline: the two added tests under Miri, aarch64 +aes
( cd $S/pr3397 && RUSTFLAGS=-Ctarget-feature=+aes CARGO_TARGET_DIR=../tgt-miri cargo +nightly miri test --target aarch64-unknown-linux-gnu --lib -- runs::tests::miri_b5_review_fresh runs::tests::miri_b5_review_out > ../r2-miri-base.log 2>&1; echo exit $? >> ../r2-miri-base.log ) &
# (c) qemu release, 20k-case adversarial and the rest natively-emulated
( cd $S/pr3397 && CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_RUNNER="qemu-aarch64 -cpu max -L /usr/aarch64-linux-gnu" CARGO_TARGET_DIR=../tgt-qemu cargo test --release --target aarch64-unknown-linux-gnu --lib -- miri_b5_review > ../r2-qemu.log 2>&1; echo exit $? >> ../r2-qemu.log ) &
# (b) mutants 5 and 6 against the added tests
( cd $S/mut && export RUSTFLAGS=-Ctarget-feature=+aes CARGO_TARGET_DIR=../tgt-mut
  for m in "914|s/m \/ 64 + 3/m \/ 64 + 1/|runs::tests::miri_b5_review_fresh" "1186|s/min(255) - 32/min(256) - 32/|runs::tests::miri_b5_review_out"; do
    IFS='|' read -r l e t <<< "$m"; sed -i "${l}${e}" src/runs.rs
    echo "=== MUTANT src/runs.rs:$l ($t)"; git diff -U0 -- src/runs.rs | grep '^[-+][^-+]'
    cargo +nightly miri test --target aarch64-unknown-linux-gnu --lib -- "$t" > ../r2-mut-$l.log 2>&1; rc=$?
    if [ $rc -eq 0 ]; then echo SURVIVED; else echo "KILLED (rc $rc): $(grep -m1 -E 'Undefined Behavior|panicked' ../r2-mut-$l.log)"; fi
    git checkout -q -- src/runs.rs
  done > ../r2-mut.out 2>&1; echo done >> ../r2-mut.out ) &
wait
