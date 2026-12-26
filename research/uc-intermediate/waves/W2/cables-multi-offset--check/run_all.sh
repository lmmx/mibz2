#!/bin/sh
# Replay of every number in ../cables-multi-offset--check.md. Wall times on the shared 4-core VM (2 threads):
# TRAIN ~1 min, DEV ~0.5 min, HELD x1 ~0.8 min, distinct HELD ~0.4 min, synthetic + corrupted-map tests ~1 min.
# HELD steps run only with CMO_RUN_HELD=1 (the forecast in the .md was frozen before they were first run).
set -eu
D=/home/user/mibz2/research/uc-intermediate/waves/W2/cables-multi-offset--check
DATA=${UC_DATA:-/tmp/claude-0/s/999598212557/scratchpad/uc/data}
DUMPS=${CMO_DUMPS:-/tmp/claude-0/s/999598212557/scratchpad/cmo_check}
mkdir -p "$DUMPS/syndata/syn"
cd "$D/rs" && CARGO_TARGET_DIR="$D/rs/target" cargo build --release --offline
cd "$D"
BIN=./rs/target/release/cmo-check
TX="so:1,so:8,so:32,mo:1,mo:8,mo:32"
LX="so:4,so:6,so:8,so:10,so:12,so:14,so:16,so:20,so:24,so:28,so:32,so:40,so:48,mo:4:8,mo:8:8,mo:12:12,mo:16:16,mo:32:28,mo:32:32"
DTX="so:1,so:8,mo:1,mo:8"
DLX="so:4,so:8,so:12,so:16,so:20,so:24,so:32,so:40,mo:8:8,mo:16:16,mo:32:28"
# 1. TRAIN without the RLE1 clear (comparison with the inventor's word-mode totals) and with it (priced)
CMO_TEXT=$TX CMO_LANES="so:4,so:8,so:16,so:20,so:24,so:28,so:32,mo:4:8,mo:8:8,mo:16:16,mo:32:28,mo:32:32" \
  $BIN "$DATA" x1 2 $(cat out/train_ids.txt) > "$DUMPS/train.jsonl"
python3 agg_check.py "$DUMPS/train.jsonl" > out/train.tot.json
CMO_RLE_CLEAR=1 CMO_TEXT=$TX CMO_LANES=$LX $BIN "$DATA" x1 2 $(cat out/train_ids.txt) > "$DUMPS/train_main.jsonl"
python3 agg_check.py "$DUMPS/train_main.jsonl" > out/train_main.tot.json
python3 price_check.py out/train_main.tot.json "x1 TRAIN (RLE1 clear)" > out/price_train.txt
# 2. DEV distinct
CMO_RLE_CLEAR=1 CMO_TEXT=$DTX CMO_LANES=$DLX $BIN "$DATA" distinct 2 $(cat out/dev_ids.txt) > "$DUMPS/dev_main.jsonl"
python3 agg_check.py "$DUMPS/dev_main.jsonl" > out/dev_main.tot.json
python3 price_check.py out/dev_main.tot.json "distinct DEV (x1-eq by m)" > out/price_dev.txt
# 3. exactness: synthetic adversarial blocks (RLE1 clear off / on) and corrupted link maps
python3 synth.py "$DUMPS/syndata/syn" > out/synth_cases.txt
SIDS=$(tail -n +2 "$DUMPS/syndata/syn/manifest.tsv" | cut -f1 | tr '\n' ' ')
for rc in 0 1; do
  CMO_RLE_CLEAR=$rc CMO_TEXT="so:1,so:4,mo:1,mo:4" CMO_LANES="so:1,so:2,so:4,so:8,mo:1:1,mo:1:4,mo:4:8" \
    $BIN "$DUMPS/syndata" syn 1 $SIDS > "$DUMPS/syndata/syn_rc$rc.jsonl"
done
python3 syn_report.py "$DUMPS/syndata" > out/synth_report.txt
: > out/malformed_check.txt
for k in 0 1 7 200; do
  echo "x1 TRAIN sample, corrupt k=$k" >> out/malformed_check.txt
  CMO_CORRUPT=$k CMO_TEXT="" CMO_LANES="so:8,so:32,mo:4:8,mo:32:28" $BIN "$DATA" x1 2 0 5 13 27 44 61 75 98 116 > "$DUMPS/corrupt_$k.jsonl"
  python3 malformed_check.py "$DUMPS/corrupt_$k.jsonl" >> out/malformed_check.txt
done
for k in 1 3 30; do
  echo "synthetic, corrupt k=$k" >> out/malformed_check.txt
  CMO_CORRUPT=$k CMO_TEXT="" CMO_LANES="so:1,so:4,mo:1:1,mo:4:8" $BIN "$DUMPS/syndata" syn 1 $SIDS > "$DUMPS/syndata/syn_corrupt$k.jsonl"
  python3 malformed_check.py "$DUMPS/syndata/syn_corrupt$k.jsonl" >> out/malformed_check.txt
done
# 4. HELD (only after the frozen forecast)
if [ "${CMO_RUN_HELD:-0}" = 1 ]; then
  CMO_ALLOW_HELD=1 CMO_RLE_CLEAR=1 CMO_TEXT=$TX CMO_LANES=$LX $BIN "$DATA" x1 2 $(cat out/held_ids.txt) > "$DUMPS/held_main.jsonl"
  CMO_ALLOW_HELD=1 CMO_RLE_CLEAR=1 CMO_TEXT=$DTX CMO_LANES=$DLX $BIN "$DATA" distinct 2 $(cat out/dheld_ids.txt) > "$DUMPS/dheld_main.jsonl"
  python3 agg_check.py "$DUMPS/held_main.jsonl" > out/held_main.tot.json
  python3 agg_check.py "$DUMPS/dheld_main.jsonl" > out/dheld_main.tot.json
  python3 price_check.py out/held_main.tot.json "x1 HELD (ord >= 117)" > out/price_held.txt
  python3 price_check.py out/dheld_main.tot.json "distinct HELD (x1-eq by m)" > out/price_dheld.txt
fi
python3 compare_inventor.py > out/compare_inventor.txt
sha256sum "$DUMPS"/*.jsonl > out/dumps.sha256
