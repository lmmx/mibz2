"""Compact views of operation and screen data. Values are time ratios, lower is better."""
import re, csv, statistics as st, itertools, sys
from collections import defaultdict
from pathlib import Path
from score import load,ratio
data=Path(sys.argv[1])
counts=[tuple(map(int,match)) for match in re.findall(r'blocks (\d+) pre (\d+) runs (\d+) filled (\d+) literals (\d+) post (\d+)',(data/'census.log').read_text())][::3]
ops=defaultdict(lambda:defaultdict(list))
for line in (data/'census.txt').read_text().splitlines():
    if line.startswith('#'):
        name=line.split()[-1]
    else:
        _,_,stage,n,amount,ns,*_=line.split(',')
        ops[name][stage].append(int(ns)/1e6)
print('file blocks inverted runs filled literals output RLEratio copy_ms plan_ms edited_ms unrle_ms fill_ms')
for name,(blocks,size,runs,filled,literals,post) in zip(ops,counts,strict=True):
    assert size-runs*5==literals and filled+literals==post
    print(name,blocks,size,runs,filled,literals,post,round(post/size,5),*[round(st.mean(ops[name][k]),3) for k in ('copy','plan','edited','bare','fills')])
for name in ['primary','parallel','high','breadth','one','mix','transfer','R']:
    path=data/(name+'.csv')
    if not path.exists():continue
    print(name,'input workers arm later_D later_J batch_D batch_J')
    grouped=load(path)
    for seq,w,l,cap in grouped:
        if l!='D':continue
        for a in ('S','F','R','reader'):
            if a not in grouped[seq,w,l,cap]:continue
            print(seq,w,a,*[round(ratio(g[a],g['base'],m)[0],3) for m in ['later','sum'] for g in [grouped[seq,w,j,cap] for j in 'DJ']])
