#!/bin/sh
# Reconciler re-runs (run from anywhere; S = scratch, R = this dir). No HELD block is read; synthetic cases only.
S=/tmp/claude-0/s/999598212557/scratchpad/rec
R=/home/user/mibz2/research/uc-intermediate/waves/W2/ag-reconcile/reconcile
W2=/home/user/mibz2/research/uc-intermediate/waves/W2
# 1. gather the readers' scaled witnesses (copies, renumbered) into $S/synth
python3 -I $R/cmd/gather_witnesses.py /tmp/claude-0/s/999598212557/scratchpad $S
# 2. W2 composed body: fk2 checked + unchecked constructor (bytes compared) -> ck checked consumer
FK=fk2 python3 -I $W2/spi--check/tools/malformed_run.py $S 141 144 145 240 241 256 303 304 305 401 402 > $R/out/rerun-fk2.jsonl 2> $R/out/rerun-fk2.err
# 3. cases the driver labels MISMATCH: set the oracle CHECK value final_n to the consumer's own wired length and rerun
python3 -I $R/cmd/w2_patch_final_n.py $S 145 241 256 305 > $R/out/rerun-patched.txt
# 4. recompile the six Lean models from copies (Lean 4.37.1)
#    see out/lean-recompile.txt; copies in $S/lean
