# ag-reconcile/algebraic-reductions: commands behind every file in out/ (run from this directory, A=$PWD).
# S = /tmp/claude-0/s/999598212557/scratchpad ; UC = $S/uc/data (campaign captures; TRAIN = x1 ord < 117 only).
# CK = $S/ag/algebraic-reductions/research/spi-algebraic-reductions (read-only extract of origin/research/spi-algebraic-reductions @ d7822bc1).
# Pass 1 (interrupted session) produced the files marked [p1]; their command lines are taken from the "$ ..." headers
# and the scripts in cmd/. Pass 2 (this session) re-ran the items marked [p2] and added the new ones.

# 0. pins
git -C /home/user/mibz2 rev-parse --short=8 origin/research/spi-algebraic-reductions          # d7822bc1
cp -r $CK/{lean,bcsc-kernel,scripts} src/ ; cp $CK/out/* src/out-checkpoint/                 # [p1] copies; sha256 equal (report s1)
cp src/scripts/*.py cmd/ckpt/                                                                 # [p1] unmodified copies used by cmd/*.py

# 1. Lean
L=$S/lean/lean-4.37.1-linux/bin/lean
(cd $S/agr-alg/leanrun && cp $A/src/lean/SPI.lean . && time $L SPI.lean) > out/lean-compile.txt          # [p1]; [p2] -> out/lean-compile-rerun.txt (identical)
sha256sum SPI.lean > out/lean-sha256.txt                                                                    # [p1]
grep -nwE 'sorry|admit|axiom|native_decide|ofReduceBool|unsafe|partial|implemented_by|extern|opaque' src/lean/SPI.lean > out/lean-grep2.txt   # [p2]
$L cmd/SPI_axioms.lean > out/lean-axioms-all.txt          # [p2] copy + #print axioms for the 14 theorems the file does not print
$L cmd/lean-fuzz/SPIFuzz.lean > out/lean-fuzz.txt         # [p1] copy + exhaustive fuzz section (texts <= 7, columns <= 6 over {a,b,','})

# 2. BCSC kernels (checkpoint crate, unmodified; sha256 of main.rs/v2.rs equal to the checkpoint's)
(cd src/bcsc-kernel && CARGO_TARGET_DIR=$S/agr-alg/target cargo build --release --offline)                 # [p1]
(cp -r src/bcsc-kernel $S/agr-alg/build2/ && cd $S/agr-alg/build2/bcsc-kernel && CARGO_TARGET_DIR=$S/agr-alg/target2 cargo build --release --offline)  # [p2]
B=$S/agr-alg/target/release
$B/bcsc-kernel $UC x1 psi dec check 0 10 37 73 90 ; ... psi inc / lf dec           > out/bcsc-x1-check.txt     # [p1]
$B/bcsc-kernel $UC x1 {psi dec,psi inc,lf dec} check $(seq 0 116); $B/v2 $UC x1 {dec,inc} check $(seq 0 116) > out/bcsc-x1-train117.txt  # [p1]
$S/agr-alg/target2/release/{bcsc-kernel,v2} ... check $(seq 0 116)                > out/bcsc-x1-train117-rerun.txt  # [p2] fresh build, identical
for s in "records 0 1 2" "random 0 1 2" "text 0 4"; do $B/bcsc-kernel $UC $s ...; done > out/bcsc-controls.txt   # [p2] corpora absent: not re-run
# W2 synthetic adversarial set (spi--check tools/synth_check.py, synth_overflow.py, synth_admissible.py; dir $S/spi-check/synth):
for i in 1..20 30..36; do timeout 60 $B/bcsc-kernel $S/spi-check synth {psi,lf} dec check $i; $B/v2 ... dec {check,bench} $i; done > out/bcsc-synth.txt  # [p1]

# 3. E1 (i9 geometry; ROI = symbol bcsc_v2; blocks x1 0 37 73 90 as the checkpoint)
for LL in 262144,4,64 2097152,16,64; do valgrind --tool=cachegrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=$LL \
  --cachegrind-out-file=$S/agr-alg/cg/v2dec.${LL%%,*}.out $B/v2 $UC x1 dec bench 0 37 73 90; done   # [p1] -> out/v2dec.*.log
python3 cmd/cg_parse.py $S/agr-alg/cg/v2dec.262144.out --fn bcsc_v2,main,memcpy,memmove,alloc,malloc,sort,free,realloc,grow > out/cg-v2dec.262144.json   # [p1] (same for 2097152)
valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64 $B/v2 $UC x1 dec bench 0 37 73 90   # [p1] (and LL 2 MiB)
callgrind_annotate --inclusive=yes $S/agr-alg/cg/v2dec.cl.out > $S/agr-alg/cg/v2dec.cl.incl.txt           # [p1] -> out/callgrind-v2dec-inclusive.txt
python3 cmd/price_bcsc.py $A > out/price-bcsc.txt          # [p1] re-derivation of the checkpoint's conversion + W2 formula
python3 cmd/bcsc_full_ledger.py $A > out/bcsc-full-ledger.txt   # [p2] full-constructor ledger, traffic, corrected floor
python3 - (inline, report s5)  > out/bcsc-sort-volume.txt  # [p2] sort volume from the checkpoint's own bcsc-x1-deep.json

# 4. census and structure scripts (checkpoint's, TRAIN only)
python3 cmd/ckpt/nested_census_ids.py --data $UC --ids 0,10 --out out/nested-census-0-10.json      # [p1]
python3 cmd/ckpt/nested_census.py --data $UC --out out/nested-census-train117.json                 # [p1] 2m30s; == checkpoint JSON (0 differing fields)
python3 cmd/ckpt/schur_deep.py ... x1:0 -> out/schur-deep-x1-0.{txt,json}; synth 16 30 36 -> out/schur-deep-synth.*   # [p1]
python3 cmd/two_level_cells.py $UC 0,10,37,73 > out/two-level-cells.txt        # [p1]; [p2] -> out/two-level-cells-rerun.txt (identical)
python3 cmd/two_level_cells.py $UC 0,10,20,...,110 > out/two-level-cells-12.txt   # [p1] the checkpoint's 12 sample blocks
python3 cmd/two_level_selfcheck.py $UC 0 > out/two-level-selfcheck.txt         # [p1]

# 5. adversarial cost witnesses
python3 cmd/adv_bcsc.py $S/agr-alg 100000 12500,25000,50000,100000,200000 > out/adv-gen.txt          # [p1] raw-run blocks (decodable, not encoder output)
python3 cmd/adv_bcsc.py $S/agr-alg/adv2 90000 360000; ... adv3 180000 720000 > out/adv-gen2.txt      # [p1]
$B/v2 $S/agr-alg/adv2 adv dec bench 1 ; $B/bcsc-kernel ... > out/adv-run2.txt; valgrind (Ir) -> out/adv-ir.txt   # [p1]
UC_DATA=$S/agr-alg/{adv,adv2,adv3} W2/spi--check/fk2/target/release/spi-check-fk2 xport $S/agr-alg/xp adv <ids> > out/adv-w2-fk2.txt   # [p1]
python3 cmd/adv_rle1.py $S/agr-alg/advr 100000:20000,200000:40000 > out/advr-gen.txt                 # [p2] RLE1-valid (encoder-producible)
for id in 1 2; for m in dec inc: $B/v2 $S/agr-alg/advr adv $m check $id; $B/bcsc-kernel ... psi $m check $id   > out/advr-run.txt   # [p2]
for id in 1 2; for m in dec inc: valgrind --tool=cachegrind --cache-sim=no --branch-sim=no $B/v2 $S/agr-alg/advr adv $m bench $id   > out/advr-ir.txt   # [p2]
UC_DATA=$S/agr-alg/advr SPI_CRC=0 W2/spi--check/fk2/target/release/spi-check-fk2 xport $S/agr-alg/xpr adv 1 2 > out/advr-w2-fk2.txt   # [p2]
