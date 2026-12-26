#!/bin/sh
# W2 ag-reconcile of checkpoint research/spi-math-basis @ ece9cba1. Every command run for
# waves/W2/ag-reconcile/spi-math-basis.md, in order. Scripts were copied here first; nothing under the
# extracted checkpoint directory (scratchpad/ag/...) or any branch was written. TRAIN blocks only (ord < 117).
set -e
H=/home/user/mibz2/research/uc-intermediate/waves/W2/ag-reconcile/spi-math-basis
SRC=/tmp/claude-0/s/999598212557/scratchpad/ag/spi-math-basis/research/spi-math-basis   # read-only extraction
S=/tmp/claude-0/s/999598212557/scratchpad/agr-smb                                        # build/scratch dir
LEAN=/tmp/claude-0/s/999598212557/scratchpad/lean/lean-4.37.1-linux/bin/lean
export UC_DATA=/tmp/claude-0/s/999598212557/scratchpad/uc/data
D=$UC_DATA/x1

# 0. pin and copy (extraction files are byte-identical to the git ref)
git -C /home/user/mibz2 rev-parse --short=8 origin/research/spi-math-basis          # ece9cba1
cp $SRC/lean/SpiRef.lean $H/lean/; cp $SRC/scripts/* $H/scripts/; cp $SRC/out/* $H/out-checkpoint/
cp $SRC/rust_probe/Cargo.toml $SRC/rust_probe/Cargo.lock $H/rust_probe/; cp $SRC/rust_probe/src/main.rs $H/rust_probe/src/
for f in lean/SpiRef.lean scripts/run_cg.py scripts/spi_math_census.py rust_probe/src/main.rs out/cg_primitives.json; do
  git -C /home/user/mibz2 show origin/research/spi-math-basis:research/spi-math-basis/$f | sha256sum; done

# 1. Lean: compile the checkpoint file, audit; then the reconcile extension (r1-r5)
(cd $H/lean && $LEAN SpiRef.lean > compile.log 2>&1)                                # exit 0, 23 #print axioms lines
grep -nE 'sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by' $H/lean/SpiRef.lean | grep -v '#print axioms'
(cd $H/lean && $LEAN SpiRefPlus.lean > compile_plus.log 2>&1)                        # exit 0, 29 lines; r5 at length 5 exceeds decide's recursion depth

# 2. Rust probe (checkpoint copy) and the reconcile variant crate
CARGO_TARGET_DIR=$S/target     cargo build --release --manifest-path $H/rust_probe/Cargo.toml
CARGO_TARGET_DIR=$S/target-var cargo build --release --manifest-path $H/rust_probe_var/Cargo.toml
$S/target/release/spi-math-basis-probe synthetic                                   # > out/rust_synthetic_verify.txt
$S/target/release/spi-math-basis-probe verify $D 0 20 40 60 80 100 37 90
for b in 0 20 40 60 80 100; do $S/target-var/release/smb-var-probe check $D $b 1; done > $H/out/var_check.txt

# 3. census script (checkpoint copy) on 3 TRAIN blocks + its synthetic suite, compared field by field
python3 -I $H/scripts/spi_math_census.py --data $D --ids 0 37 90 --out $H/out/census_smoke3_rerun.json
git -C /home/user/mibz2 show origin/research/spi-math-basis:research/spi-math-basis/out/census_train117.json > $S/census_train117.json
python3 -I $H/scripts/compare_census.py $S/census_train117.json $H/out/census_smoke3_rerun.json

# 4. E1 Cachegrind at i9 geometry: the checkpoint's three primitives on its six blocks, then the variants
cd $H
SMB_BIN=$S/target/release/spi-math-basis-probe SMB_OUT=$H/out/cg_primitives_repro.json SMB_SCRATCH=$S \
  python3 -I scripts/run_cg_repro.py > out/cg_primitives_repro.log 2>&1
SMB_BIN=$S/target-var/release/smb-var-probe SMB_OUT=$H/out/cg_variants.json SMB_SCRATCH=$S \
  SMB_MODES="bench-count-u:f_order_count_pass_u:r bench-merge-u:compact_4b_merge_u:r bench-p3:merge_pass3:r bench-p3-u:merge_pass3_u:r bench-spell-gallop:oracle_dict_spell_gallop:Lambda bench-spell-orig:oracle_dict_spell_4b:Lambda" \
  python3 -I scripts/run_cg_repro.py > out/cg_variants.log 2>&1
python3 -I scripts/price_both.py out/cg_primitives_repro.json out/cg_variants.json > out/price_both.txt
# raw-output re-derivation (block 0, compact_4b_merge, LL = 256 KiB)
valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 \
  --cachegrind-out-file=$S/raw_merge_b0_l2.out $S/target/release/spi-math-basis-probe bench-merge $D 0 5
cg_annotate --auto=no --show-percs=no --threshold=0 $S/raw_merge_b0_l2.out | head -100 > out/raw_merge_b0_l2.annotate.head.txt

# 5. the checkpoint's witnesses, scaled, through W2's composed body (spi--check fk2 constructor + checked ck consumer)
python3 -I scripts/synth_ckpt_witnesses.py $S/synth > out/synth_cases.txt
FK=fk2 python3 -I scripts/malformed_run_copy.py $S/synth 101 102 103 104 105 106 107 > out/w2_body_on_ckpt_witnesses_fk2.jsonl
# consumer copy with only the oracle final_n assertion turned into a note (production has no oracle)
CARGO_TARGET_DIR=$S/target-ck cargo build --release --features checked --manifest-path $H/w2ck_noracle/Cargo.toml
for i in 101 102 103 104 105 106 107; do
  UC_DATA=$S/synth SPI_CRC=1 MALLOC_MMAP_THRESHOLD_=131072 $S/target-ck/release/spi-check-ck spi-b $S/synth/synth-xp-fk2/synth-$i.spi; done
