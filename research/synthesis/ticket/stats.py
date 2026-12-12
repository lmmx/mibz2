from statistics import median
import csv,sys
def read(name):
    return [{k:int(v)for k,v in x.items()}for x in csv.DictReader(open(name))]
a=read('counts.csv');ref=[x for x in read('../closing/proof.csv')if x['rev']==0];b=read('edits.csv')
assert len(a)==len(ref)==len(b)==431
for i,(r,s,t) in enumerate(zip(a,ref,b)):
    assert t['i']==r['i']==s['block']==i
    for x,y in zip('n r e cuts slots words appends copied depth'.split(),'n r arc cuts live words add copy depth'.split()):assert r[x]==s[y]
    assert t['crc']==s['crc'] and t['slots']==r['slots'] and t['words']==r['words']+t['altered']
for q,fields in [(a,'slots words appends copied top growth events'),(b,'edits blocks old new altered moved comb peak len')]:
    for j in fields.split():print(j,sum(x[j]for x in q),max(x[j]for x in q))
large=[x for x in a if x['n']>=500000]
assert len(large)==233
for j in 'first four sixteen lead'.split():
    x=sorted(z[j]/z['events']for z in large)
    print(j,*['%.5f'%y for y in (x[0],median(x),x[-1])])
if not sys.argv[1:]:exit()
d=read(sys.argv[1])
assert len(d)==431*5*4
for k,t in ((8,0),(8,1),(16,1),(32,1)):
    q=[x for x in d if x['grain']==k and x['edits']==t]
    print(k,t,'arena',sum(x['top']for x in q if x['trial']==0),'max reserved',max(x['reserved']for x in q))
    for f in 'locate merge close detach write expand crc full total'.split():
        def get(r):
            v=[x for x in q if x['trial']==r]
            assert len(v)==431
            return sum(x['total']-x['crc']if f=='full'else x[f]for x in v)/1e6
        prices=[get(i) for i in range(1,5)]
        print(f,'%.3f %.3f %.3f'%(min(prices),median(prices),max(prices)))
