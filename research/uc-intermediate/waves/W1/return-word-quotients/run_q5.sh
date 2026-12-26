#!/bin/sh
# Witness: fit the 64-byte literal class on x1 TRAIN, then per-block counts for B1/B2f/B3 (serial).
cd "$(dirname "$0")"
python3 -B q5.py fit $(cat train_ids.txt) > s64.json
./par.sh q5.py train_ids.txt x1 q5_train.jsonl
python3 -c "
import json; R=[json.loads(l) for l in open('q5_train.jsonl')]; assert sorted(r['id'] for r in R)==list(range(117))
S=lambda k: sum(r[k] for r in R); m=S('m')
print('blocks',len(R),'m',m,'coh',S('coh'),'coh_runs',S('coh_runs'),'visits/run',round(S('coh')/S('coh_runs'),3))
print('bands',S('bands'),'fan1_bands',S('fan1_bands'),round(S('fan1_bands')/S('bands'),4))
print('B3 elig',S('elig'),'elig64',S('elig64'),round(S('elig64')/S('elig'),4),'jw_pi64 removed',m-S('jw_pi64'),round((m-S('jw_pi64'))/m,4))
print('S64 literal coverage', json.load(open('s64.json'))['covered'])"
