#!/bin/sh
# Reconcile of origin/research/spi-foundations @ 62726e27 (exact commands run; outputs in logs/ and out/).
# R = this directory; A = the read-only extraction of the checkpoint; nothing under A was written.
R=/home/user/mibz2/research/uc-intermediate/waves/W2/ag-reconcile/spi-foundations
A=/tmp/claude-0/s/999598212557/scratchpad/ag/spi-foundations/research/spi-foundations
LEAN=/tmp/claude-0/s/999598212557/scratchpad/lean/lean-4.37.1-linux/bin/lean
export UC_DATA=/tmp/claude-0/s/999598212557/scratchpad/uc/data

git -C /home/user/mibz2 rev-parse --short=8 origin/research/spi-foundations          # 62726e27
cp $A/lean/SpiFoundations.lean $R/lean/; cp $A/scripts/*.py $R/scripts/; cp $A/out/*.json $R/orig_out/
cp $A/rs/Cargo.toml $A/rs/Cargo.lock $R/rs/; cp $A/rs/src/main.rs $R/rs/src/; cp $A/rs/src/main.rs $R/rs/main.rs   # flat copy kept (tracked in 709141a6)

# 1. Lean: compile the checkpoint file unchanged, then two appended copies (extra axiom prints; reconcile counterexamples)
(cd $R/lean && $LEAN SpiFoundations.lean > ../logs/lean_compile.log 2>&1; echo "exit=$?" >> ../logs/lean_compile.log)
(cd $R/lean && $LEAN SpiFoundations_extra_axioms.lean > ../logs/lean_extra_axioms.log 2>&1)
(cd $R/lean && $LEAN SpiFoundations_reconcile_cex.lean > ../logs/lean_cex.log 2>&1; echo "exit=$?" >> ../logs/lean_cex.log)
grep -n "sorry\|admit\|axiom\|native_decide\|ofReduceBool\|unsafe\|partial\|implemented_by" $R/lean/SpiFoundations.lean

# 2. Census and reduction scripts (copies; they write to $R/out)
(cd /home/user/mibz2 && python3 -I $R/scripts/census_structure.py 0 37 90 110 > $R/logs/census_structure.log 2>&1)
(cd /home/user/mibz2 && python3 -I $R/scripts/test_reductions.py 0 37 90 > $R/logs/test_reductions.log 2>&1)
(cd /home/user/mibz2 && python3 -I $R/scripts/check_bounds_24.py > $R/logs/check_bounds_24.log 2>&1)
(cd /home/user/mibz2 && python3 -I $R/scripts/contract_spi.py 0 90 > $R/logs/contract_spi.log 2>&1)
# (field-by-field comparisons against $R/orig_out: logs/census_compare.log, bounds24_compare.log, reductions_compare.log)

# 3. Safe-Rust prototype: build the pristine copy and an instrumented copy (dictionary size printed outside the ROI)
(cd $R/rs && CARGO_TARGET_DIR=/tmp/claude-0/s/999598212557/scratchpad/agrec-sf-target cargo build --release --offline)
(cd $R/rs_instr && CARGO_TARGET_DIR=/tmp/claude-0/s/999598212557/scratchpad/agrec-sf-target-instr cargo build --release --offline)
B=/tmp/claude-0/s/999598212557/scratchpad/agrec-sf-target/release/spi-contract-e1
$B 0 37 73 90 > $R/logs/rs_exact_4.log
/tmp/claude-0/s/999598212557/scratchpad/agrec-sf-target-instr/release/spi-contract-e1-instr $(seq 0 5 115) > $R/logs/rs_instr_24.log

# 4. E1: Cachegrind at the i9 geometry, 24 TRAIN blocks, both LL sizes, then my parser copy and re-pricing
CG=/tmp/claude-0/s/999598212557/scratchpad/agrec-sf-cg; mkdir -p $CG; cd $CG
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 --cachegrind-out-file=cg.L2.out $B $(seq 0 5 115)
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --cachegrind-out-file=cg.L3.out $B $(seq 0 5 115)
python3 -I $R/tools/cg_parse.py cg.L2.out --fn merge_packed,chase_11_packed,dfs_11_packed > $R/out/cg_L2_fn.json
python3 -I $R/tools/cg_parse.py cg.L3.out --fn merge_packed,chase_11_packed,dfs_11_packed > $R/out/cg_L3_fn.json
python3 -I $R/tools/cg_parse.py cg.L2.out --lines merge_packed > $R/out/cg_L2_merge_lines.json
cd $R && python3 -I tools/reprice.py . > logs/reprice.log

# 5. Adversarial witnesses: toy counterexamples, scaled synthetic blocks through W2's fk2 + ck and the prototype
python3 -I $R/tools/small_cex.py > $R/logs/small_cex.log
S=/tmp/claude-0/s/999598212557/scratchpad/agrec-sf-synth
python3 -I $R/tools/adv_synth.py $S > $R/logs/adv_synth.log
FK=fk2 python3 -I $R/tools/malformed_run.py $S 101 102 103 > $R/out/adv-w2-fk2.jsonl
for b in 0 1 2; do UC_DATA=$S timeout 60 /tmp/claude-0/s/999598212557/scratchpad/agrec-sf-target-instr/release/spi-contract-e1-instr $b; done > $R/logs/adv-ckpt-proto.log 2>&1

# 6. Probes: singleton-tail events, corrected prose fixture
python3 -I $R/tools/singleton_events.py 0 37 90 110 > $R/logs/singleton_events.log
(cd /home/user/mibz2 && python3 -I $R/tools/prose_fixed.py > $R/logs/prose_fixed.log)
