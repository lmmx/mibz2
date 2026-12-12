from statistics import median
import csv,sys,gzip
d=[{k:(v if k=='tag' else int(v)) for k,v in row.items()} for row in csv.DictReader(open(sys.argv[1]))]
if len(sys.argv)>2:
    old=[dict(zip(('b','k','g','cut','m','l','lazy','eager','lead','when','near','patch','bytes','holes','peak'),map(int,s.split())))for s in list(gzip.open(sys.argv[2],'rt'))[1:]]
    for name,group in (('E',16),('D',8),('X',1)):
        p=[r for r in old if r['k']>=2 and r['g']==group and r['cut']==(0 if group==16 else 4096)]
        q=[r for r in d if r['tag']==name]
        assert len(p)==len(q)==862
        for r,s in zip(p,q):
            for x in 'b k m lazy lead when near patch holes peak'.split():
                assert r[x]==s[x],(name,x,r,s)
            assert r['bytes']==s['bytes']
def prices(k):
    a=[x for x in d if x['k']==k]
    out=list(dict.fromkeys(x['tag']for x in a))
    c={t:[x for x in a if x['tag']==t] for t in out}
    print('power',k)
    print('tag lead plow worst exact patch pct bytes holes partial near ordered hard extra stale longest last safe changes')
    print('lazy',median(x['lazy']for x in c['E']if x['m']>=100000),'excess max',max(x['excess']for x in c['E']))
    for t,r in c.items():
        assert [x['b']for x in r]==list(range(431))
        big=[x for x in r if x['m']>=100000]
        assert len(big)==233
        total=lambda j:sum(x[j]for x in r)
        assert total('m')==71778529 and (4*total('fold'))%(1<<64)==2207528678264994632
        md=lambda j:median(x[j]for x in big)
        gap=[x['lead']-x['lazy']for x in big]
        print(t,md('lead'),median(gap),max(gap),gap.count(0),total('patch'),'%.4f'%(100*total('patch')/(4*total('f'))),*[total(j) for j in 'bytes holes partial near ordered hard worst dummy'.split()],max(x['chain']for x in r),md('last'),md('safe'),total('viol'))
    if 'C' in c:
        for t in 'PAMDFOBZ':
            pairs=[(x,y) for x,y in zip(c['C'],c[t]) if x['m']>=100000]
            dx=[x['lead']-y['lead']for x,y in pairs]
            print('C vs',t,'min max same higher',min(dx),max(dx),dx.count(0),sum(x>0 for x in dx))
        print('max last',max(x['last']for x in c['C']))
for k in (2,4):prices(k)
a={k:[x for x in d if x['k']==2 and x['tag']==k] for k in 'BCZOM'}
for t,r in a.items():
    assert [x['lead']for x in r]==[x['lead']for x in a['M']]
    print('all',t,'max last, when, advance',max(x['last']for x in r),max(x['when']for x in r),sum(x['advance']for x in r))
assert sum(x['viol'] for x in a['B'])==0
