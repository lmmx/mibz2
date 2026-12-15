#!/bin/bash
# Reviewer's mutation run: each mutant weakens one bound a NEON/PMULL SAFETY comment relies on;
# Miri (aarch64, +aes) on the PR's Miri tests plus the reviewer's adversarial test must fail it.
cd /tmp/claude-0/s/678931051684/scratchpad/mut
export RUSTFLAGS=-Ctarget-feature=+aes CC_aarch64_unknown_linux_gnu=aarch64-linux-gnu-gcc CARGO_TARGET_DIR=../tgt-mut
M=(
 "src/mtf.rs|473|s/n + 64 <= max/n + 48 <= max/|runs::tests::miri_b5_review"
 "src/rle.rs|258|s/i + 80 <= n/i + 72 <= n/|rle::tests::miri_"
 "src/rle.rs|622|s/i + 19 <= n/i + 18 <= n/|rle::tests::miri_"
 "src/crc.rs|221|s/1..blocks/1..=blocks/|crc::tests::miri_"
 "src/runs.rs|914|s/m \/ 64 + 3/m \/ 64 + 1/|runs::tests::miri_runs_front"
 "src/runs.rs|1186|s/min(255) - 32/min(256) - 32/|runs::tests::miri_b5_review"
)
for m in "${M[@]}"; do
  IFS='|' read -r f l e t <<< "$m"
  sed -i "${l}${e}" "$f"
  if git diff --quiet -- "$f"; then echo "MUTANT $f:$l NOT APPLIED"; continue; fi
  echo "=== MUTANT $f:$l $e ($t)"; git diff -U0 -- "$f" | grep '^[-+][^-+]'
  log=../mut-$(basename $f)-$l.log
  timeout 2400 cargo +nightly miri test --target aarch64-unknown-linux-gnu --lib -- "$t" > $log 2>&1
  rc=$?
  if [ $rc -eq 0 ]; then echo "SURVIVED (rc 0)"; else echo "KILLED (rc $rc): $(grep -m1 -E 'Undefined Behavior|panicked|^error' $log)"; fi
  git checkout -q -- "$f"
done
git status --short
