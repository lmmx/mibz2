#!/bin/sh
# W1 text-order-reconstruction: tor-census (copied crate, identical main.rs sha256 b7ca077b...) and twin_check
# (copy with only the train-only assert lifted). TRAIN reproduction sample first, then x1 HELD.
D=/home/user/mibz2/research/uc-intermediate/waves/W2/w1-held-verify
DATA=${UC_DATA:-/tmp/claude-0/s/999598212557/scratchpad/uc/data}
cd $D
BIN=$D/tor/target/release/tor-census
$BIN "$DATA" x1 0 10 20 30 40 50 60 70 80 90 100 110 116 > repro/tor-train13.jsonl
python3 scripts/twin_check_held.py 0 60 116 > repro/twin-train3.jsonl
XH=$(python3 -c "import sys; sys.path.insert(0,'/home/user/mibz2/research/uc-intermediate/tools'); import blocks as B; print(' '.join(map(str,B.split('x1')[1])))")
$BIN "$DATA" x1 $XH > out/tor-x1-held.jsonl
wc -l repro/tor-train13.jsonl repro/twin-train3.jsonl out/tor-x1-held.jsonl
