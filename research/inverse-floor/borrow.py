import csv, statistics
rows=[{k:int(v) for k,v in t.items()} for t in csv.DictReader(open('borrow.tsv'),delimiter='\t')]
assert len(rows)==3*431
for mode in (0,1,2):
    r=[z for z in rows if z['mode']==mode]
    assert len(r)==431 and all(z['n']==z['paid'] for z in r)
    def total(k):return sum(z[k] for z in r)
    print('mode',mode,'sum / max')
    for k in r[0]:
        if k in ('block','mode'):continue
        print(k,total(k),max(z[k] for z in r))
    work=total('fresh')+total('copies')
    if not mode:base=work
    print('work',work,work/total('n'),work/base,'multi blocks',sum(z['cycles']>1 for z in r))
    print('timing in ms ×1 diagnostic',[round(total(k)/1e6,3) for k in r[0] if k.endswith('_ns')])
g=[t for t in rows if t['mode']==1]
h=[t for t in rows if t['mode']==2]
for k in ('fresh','literal_bytes','copies','copied_bytes','frames','find','extra'):
    print('differ',k,sum(z[k]!=t[k] for z,t in zip(g,h)))
