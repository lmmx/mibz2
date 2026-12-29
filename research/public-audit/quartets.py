"""Reconstruct reference RLE1 frames from a second decoder's *output*.

Use per-block cut lengths in the cost map. A run that crosses a block
boundary must be split. We check whether that segmentation can account for
every n, run count and sum of extra bytes. This alone cannot establish the
original encoder's choices, alignment in the spelling buffer or cache state.
"""
from collections import Counter
from pathlib import Path
import csv,re,sys,hashlib
A=Path(__file__).resolve().parent
costs=list(csv.DictReader((A.parent/'cost-map/results/block-costs.tsv').open(),delimiter='\t'))
pattern=re.compile(rb'(.)\1{3,}',re.S)
digest=hashlib.sha256()
total=Counter();miss=[];size=0
for r in costs:
    payload=sys.stdin.buffer.read(int(r['out_bytes']))
    assert len(payload)==int(r['out_bytes'])
    digest.update(payload);size+=len(payload)
    counts=Counter()
    for m in pattern.finditer(payload):
        chunks,rem=divmod(m.end()-m.start(),255)
        if chunks:counts[251]+=chunks
        if rem>=4:counts[rem-4]+=1
    diff=sum((k-1)*v for k,v in counts.items())
    assert len(payload)-diff==int(r['n']),(r['block'],diff)
    if int(r['is_open']):
        pairs=(sum(counts.values()),sum(k*v for k,v in counts.items()))
        want=(int(r['rle1_runs']),int(r['rle1_extra_bytes']))
        if pairs!=want:miss.append((r['block'],pairs,want))
        total.update(counts)
assert sys.stdin.buffer.read(1)==b''
print('All',len(costs),'blocks, recovered n. Output SHA256',digest.hexdigest(),size)
assert digest.hexdigest()=='3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf'
print('Open discrepancies',len(miss),miss[:4])
print('Reference frame assumption on 233 open blocks')
print('Frame count',sum(total.values()),'mean',sum(total.values())/233,'sum k',sum(k*v for k,v in total.items()))
print('k=0',total[0],'k=1',total[1],'k>=2',sum(v for k,v in total.items() if k>=2))
print('lost',total[0],'gained',sum((k-1)*v for k,v in total.items() if k>=2),'net',sum((k-1)*v for k,v in total.items()))
print(sorted(total.items()))
