#!/bin/sh
# Checker witness for return-word-quotients (W1). Order matters: TRAIN/DEV first, freeze, then HELD.
cd "$(dirname "$0")"
python3 -B bf.py 20000 | tee bf_out.txt                                    # combinatorial exactness + refusal equivalence
for j in 0 1 2; do ids=$(awk -v j=$j '(NR-1)%3==j' train_ids.txt | tr '\n' ' '); python3 -B h0.py $ids > h0_part$j.json & done; wait
python3 -B -c "
import json, numpy as np
h = sum(np.array(json.load(open(f'h0_part{j}.json'))['hist']) for j in range(3)); top = np.argsort(-h, kind='stable')[:64].tolist()
json.dump(dict(S64=top, covered=float(h[top].sum()/h.sum()), source='h0 TRAIN literal-row histogram, top 64'), open('s64_check.json','w'))"
./par.sh train_ids.txt x1 c1_train.jsonl 3 && python3 -B agg.py c1_train.jsonl "x1 TRAIN" > agg_train.txt
./par.sh dev_ids.txt distinct c1_dev.jsonl 3 && python3 -B agg.py c1_dev.jsonl "distinct DEV" > agg_dev.txt
python3 -B spot.py $(tr '\n' ' ' < train_ids.txt) > spot_train.txt
python3 -B price_check.py c1_train.jsonl "x1 TRAIN" c1_dev.jsonl "distinct DEV" > price_check_train.txt
sha256sum -c FROZEN_TRAIN.sha256 || echo "NOTE: re-run differs from the frozen inputs"
# HELD (read only after the freeze above)
./par.sh held_x1_ids.txt x1 c1_held_x1.jsonl 3 && python3 -B agg.py c1_held_x1.jsonl "x1 HELD" > agg_held_x1.txt
./par.sh held_distinct_ids.txt distinct c1_held_distinct.jsonl 3 && python3 -B agg.py c1_held_distinct.jsonl "distinct HELD" > agg_held_distinct.txt
cp price_check_out.json price_check_out_train.json
python3 -B price_check.py c1_held_x1.jsonl "x1 HELD" c1_held_distinct.jsonl "distinct HELD" > price_check_held_full.txt
mv price_check_out.json price_check_out_held.json; mv price_check_out_train.json price_check_out.json
cat agg_train.txt agg_dev.txt agg_held_x1.txt agg_held_distinct.txt
