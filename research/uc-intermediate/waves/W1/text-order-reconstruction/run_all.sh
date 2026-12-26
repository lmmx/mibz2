#!/bin/sh
# Replay every count in ../text-order-reconstruction.md (TRAIN x1 and 12 distinct DEV blocks only; no HELD).
# Wall times on the 4-core VM with -P 3: census ~6 min, twin check ~25 min, the rest < 1 min.
set -e
D=/home/user/mibz2/research/uc-intermediate/waves/W1/text-order-reconstruction
DATA=${UC_DATA:-/tmp/claude-0/s/999598212557/scratchpad/uc/data}
cd "$D/rs" && CARGO_TARGET_DIR="$D/rs/target" cargo build --release --offline
cd "$D"
python3 -c "print(' '.join(str(i) for i in range(117)))" > out/train_ids.txt
tr ' ' '\n' < out/train_ids.txt | xargs -P 3 -n 13 ./rs/target/release/tor-census "$DATA" x1 > out/train.jsonl
python3 agg.py out/train.jsonl > out/train.agg.txt
tr ' ' '\n' < out/dev_ids.txt | xargs -P 3 -n 4 ./rs/target/release/tor-census "$DATA" distinct > out/dev12.jsonl
python3 agg.py out/dev12.jsonl > out/dev12.agg.txt
tr ' ' '\n' < out/train_ids.txt | xargs -P 3 -n 10 python3 twin_check.py > out/twin_train.jsonl
python3 twin_agg.py out/twin_train.jsonl out/train.jsonl > out/twin_train.agg.txt
python3 -c "print(' '.join(str(x) for x in range(0, 117, 10)))" > out/dist_ids.txt
tr ' ' '\n' < out/dist_ids.txt | xargs -P 3 -n 4 python3 twin_dist.py > out/twin_dist12.jsonl
tr ' ' '\n' < out/dist_ids.txt | xargs -P 3 -n 4 python3 twin_class.py > out/twin_class12.jsonl
python3 price.py > out/price.txt
