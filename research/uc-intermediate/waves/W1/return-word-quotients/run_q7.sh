#!/bin/sh
# Witness: same-byte literal pairs and dead rows starting 'aa' (x1 TRAIN) -> q7_train.jsonl, agg_q7.txt
cd "$(dirname "$0")" && ./par.sh q7.py train_ids.txt x1 q7_train.jsonl && python3 -c "
import json; R=[json.loads(l) for l in open('q7_train.jsonl')]; assert sorted(r['id'] for r in R)==list(range(117))
S=lambda k: sum(r[k] for r in R); m=S('m')
print('blocks',len(R),'m',m,'aa',S('aa'),round(S('aa')/m,4),'dead',S('dead'),round(S('dead')/m,4),'dead_aa',S('dead_aa'),round(S('dead_aa')/m,5))" | tee agg_q7.txt
