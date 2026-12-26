#!/bin/sh
# Exactness of the Rust kernel (merge3 + dfs2, serial) on all TRAIN x1 blocks and all DEV distinct blocks (checked
# and unchecked builds), the v1 kernel with 8 interleaved lanes and 32 root chunks on TRAIN, and the synthetic
# adversarial set (synth.py).  check2 spells n bytes along p's cycle of the constructed Psi_X and compares with T;
# stderr notes (out/*.err) flag any block that is not a single cycle (none expected on captures).
cd "$(dirname "$0")"
K=kernel/target/release/spi-forest-kernel
KU=kernel/target/unchecked/release/spi-forest-kernel
$K check2 x1 , 1 1 1 $(seq 0 116) > out/exact-x1-train-chk.jsonl 2> out/exact-x1-train-chk.err &
$KU check2 x1 , 1 1 1 $(seq 0 116) > out/exact-x1-train-unc.jsonl 2> out/exact-x1-train-unc.err &
wait
$K check2 distinct , 1 1 1 $(cat out/dev.ids) > out/exact-distinct-dev-chk.jsonl 2> out/exact-distinct-dev-chk.err &
$KU check2 distinct , 1 1 1 $(cat out/dev.ids) > out/exact-distinct-dev-unc.jsonl 2> out/exact-distinct-dev-unc.err &
wait
$K check x1 , 8 32 1 $(seq 0 116) > out/exact-x1-train-v1-k8m32.jsonl 2> out/exact-x1-train-v1-k8m32.err
SYN=/tmp/claude-0/s/999598212557/scratchpad/spi-synth
[ -d $SYN/synth ] || python3 synth.py $SYN > /dev/null
UC_DATA=$SYN $K check2 synth , 1 1 1 0 50 100 150 200 > out/exact-synth-chk.jsonl 2> out/exact-synth-chk.err
for f in out/exact-*.jsonl; do
  e=${f%.jsonl}.err
  echo "$f: $(grep -c '"exact":true' $f)/$(wc -l < $f) exact, $(grep -c '"covered_ok":true' $f) coverage-ok, $(grep -c '"refused":true' $f) refused, $(grep -c 'not a single-cycle' $e) not-single-cycle notes"
done
