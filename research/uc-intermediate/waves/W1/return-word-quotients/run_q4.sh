#!/bin/sh
# Witness for body B3: fit the frozen byte order pi on x1 TRAIN, then evaluate the J-walk on TRAIN (serial).
cd "$(dirname "$0")"
python3 -B q4.py fit $(cat train_ids.txt) > pi.json
python3 -B q4.py eval $(cat train_ids.txt) > q4_train.jsonl
python3 -c "
import json; R=[json.loads(l) for l in open('q4_train.jsonl')]; assert sorted(r['id'] for r in R)==list(range(117))
m=sum(r['m'] for r in R); v=sum(r['jw_pi'] for r in R); e=sum(r['elig'] for r in R)
print('blocks',len(R),'m',m,'elig',e,round(e/m,4),'visits',v,'removed',m-v,round((m-v)/m,4))"
