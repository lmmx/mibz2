#!/bin/sh
# Replay every count in ../cables-multi-offset.md (x1 TRAIN ord < 117 and distinct DEV ord % 50 == 0 only; HELD
# is never read: mo-census and bands_export.py assert the split).
# Wall times on the shared 4-core VM: band export ~4 min, TRAIN census ~7 min (2 threads), DEV census ~13 min
# (1 thread), extended and fine theta sweeps ~3 min, dmove ~1 min, aggregation and pricing < 1 min.
# Census dumps (*.jsonl) are large: they are written to $MO_DUMPS (default: the scratchpad), not to out/.
# out/jsonl.canon.sha256 holds their sha256 with lines sorted by block id (canon_hash.py).
set -eu
D=/home/user/mibz2/research/uc-intermediate/waves/W2/cables-multi-offset
DATA=${UC_DATA:-/tmp/claude-0/s/999598212557/scratchpad/uc/data}
BANDS=${MO_BANDS:-/tmp/claude-0/s/999598212557/scratchpad/mo_bands}
DUMPS=${MO_DUMPS:-/tmp/claude-0/s/999598212557/scratchpad/mo_out}
mkdir -p "$BANDS/x1" "$BANDS/distinct" "$DUMPS"
cd "$D/rs" && CARGO_TARGET_DIR="$D/rs/target" cargo build --release --offline
cd "$D"
BIN=./rs/target/release/mo-census
python3 -c "print(' '.join(str(i) for i in range(117)))" > out/train_ids.txt
python3 -c "print(' '.join(str(i) for i in range(0, 3000, 50)))" > out/dev_ids.txt

# 1. Open's seal bands per queue rank (code-equality mode), from the W1 exact elimination replay.
if [ "${MO_SKIP_BANDS:-0}" != 1 ]; then
  python3 bands_export.py "$BANDS" x1 $(cat out/train_ids.txt) > out/bands_train.txt
  python3 bands_export.py "$BANDS" distinct $(cat out/dev_ids.txt) > out/bands_dev.txt
fi

# 2. Census: word and code equality, text-order oracle (SO / MO / MOF) and Open's lane schedule (SO, MO hp 1..16,
#    sentinel variants), theta 1..32.
$BIN "$DATA" x1 2 "$BANDS" $(cat out/train_ids.txt) > "$DUMPS/train.jsonl"
$BIN "$DATA" distinct 1 "$BANDS" $(cat out/dev_ids.txt) > "$DUMPS/dev.jsonl"
# 3. Extended and fine theta sweeps (code equality only) and the offset-movement counters.
MO_THS=16,32,64,128,256 MO_ONLY=lanes_so,lanes_mo8,lanes_mo16,lanes_mo32 MO_CODE_ONLY=1 \
  $BIN "$DATA" x1 1 "$BANDS" $(cat out/train_ids.txt) > "$DUMPS/train_hi.jsonl"
MO_THS=20,24,28,32,36,40,48 MO_ONLY=lanes_so,lanes_mo16,lanes_mo32 MO_CODE_ONLY=1 \
  $BIN "$DATA" x1 1 "$BANDS" $(cat out/train_ids.txt) > "$DUMPS/train_fine.jsonl"
MO_ONLY=text_so,text_mo MO_CODE_ONLY=1 $BIN "$DATA" x1 1 "$BANDS" $(cat out/train_ids.txt) > "$DUMPS/train_dmove.jsonl"
python3 canon_hash.py "$DUMPS"/*.jsonl > out/jsonl.canon.sha256

# 4. Aggregate (agg.py writes <dump>.tot.json next to the dump; copy the totals into out/) and price.
python3 agg.py "$DUMPS/train.jsonl" ../../W1/text-order-reconstruction/out/twin_train.jsonl > out/train.agg.txt
python3 agg.py "$DUMPS/dev.jsonl" > out/dev.agg.txt
MO_THS=16,32,64,128,256 python3 agg.py "$DUMPS/train_hi.jsonl" > out/train_hi.agg.txt
MO_THS=20,24,28,32,36,40,48 python3 agg.py "$DUMPS/train_fine.jsonl" > out/train_fine.agg.txt
for f in train dev train_hi train_fine; do cp "$DUMPS/$f.tot.json" out/; done
python3 price.py out/train.tot.json x1 > out/price_train.txt
python3 price.py out/train_hi.tot.json x1 > out/price_train_hi.txt
python3 price.py out/train_fine.tot.json x1 > out/price_train_fine.txt
python3 price.py out/dev.tot.json dev > out/price_dev.txt
python3 summary.py out/train.tot.json out/train_fine.tot.json > out/summary_train.txt
python3 summary.py out/dev.tot.json > out/summary_dev.txt
python3 dmove.py "$DUMPS/train_dmove.jsonl" > out/dmove_train.txt
