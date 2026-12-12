import csv
from collections import Counter
def read(name):
    return [Counter({k:int(x) for k,x in row.items()}) for row in csv.DictReader(open(name),delimiter='\t')]
z=read("sail.tsv")
y=read("sail-gaps.tsv")
assert len(z)==431
t=Counter()
for r in z:t.update(r)
for k in list(z[0])[1:13]+['aops','bops','acuts','bcuts','amarks','bmarks','alit','blit','alits','blits','awide','bwide','abare','bbare','aat32','bat32']:
    print(k,t[k])
s=t['pool']+8*t['marks']+4*t['ops']+t['metadata']
b=t['pool']+8*t['marks']+4*t['aops']
assert b==75291579 and t['aops']-t['bops']==1730
print('bytes',s,'vs reference',b,'ratio',round(s/b,7),'extra ops',t['ops']-t['aops'],t['ops']-t['bops'])
print('program subtotal without 96 bits each',s-12*431,'incl 24B vector each',s+24*431)
print('additional logical 8B headers requested',2*t['pieces'],'u32 vector words',t['pieces']-431)
print('x1 store/load logical excess from ops incl 32B overpaint, each',(t['ops']-t['aops'])*32)
print('width, a / b difference before counts, blocks reduced or increased')
for w in range(8,65):
    a='a'+str(w);b0='b'+str(w)
    print(w,t[a]-t[b0],sum(r[a]>r[b0] for r in z),sum(r[a]<r[b0] for r in z))
assert all(r['aops']>=r['bops'] for r in z)
for k in ['first','other']:
    assert sum(r[k]*r['gap'] for r in y)==t['litbytes']
    assert sum(r[k] for r in y)==t['alits']
    assert sum(r[k]*((r['gap']+31)//32) for r in y)==t['aat32' if k=='first' else 'bat32']
q=sorted(((r['first']-r['other'],r['gap'],r['first']) for r in y))
print('largest excesses first, count delta, gap, first absolute',q[-12:])
print('largest deficits',q[:12])
for k in (8,16,24,32,40,48,56,64):
    print('contribution to change at each actual gap threshold',k,[(w,sum(r['first']-r['other'] for r in y if r['gap']>w)) for w in range(k,161,k)])
