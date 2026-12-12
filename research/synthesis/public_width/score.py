import sys,csv,statistics as st
from collections import Counter
from pathlib import Path
arms='open tour eager delay broad'.split()
f=Path(sys.argv[1]) if len(sys.argv)>1 else Path('.')
checks=list(csv.DictReader((f/'check.csv').open()))
assert [(r['route'],r['arm'])for r in checks]==[(k,a)for k in ('w3','seq','d10') for a in arms]
for a,path in [('delay','addresses/actual.csv'),('eager','poles/v.csv')]:
    q=next(x for x in checks if x['route']=='w3'and x['arm']==a)
    t=[r for r in csv.DictReader(open('../'+path)) if int(r['n'])>800000 and r['k']=='J'and r.get('t','0')=='0']
    assert len(t)==233
    for h,j in [('n','n'),('r','r'),('calls','calls'),('hits','hits' if a=='delay'else 'copy'),('amount','bytes'),('answers','issued'if a=='delay'else'stored'),('written','space'if a=='delay'else'fill')]:
        assert 4*sum(int(z[j])for z in t)==int(q[h]),(a,h,j,q[h])
times=list(csv.DictReader((f/'times.csv').open()))
for r in checks+times:
 assert [r[i] for i in ('bytes','blocks','fold')]==['838800784','1724','2207528678264994632']
R={i:{r['arm']:r for r in times if int(r['round'])==i}for i in range(1,11)}
assert len(times)==50 and all(set(y)==set(arms)for y in R.values())
assert set(Counter((r['arm'],r['pos'])for r in times).values())=={2}
pairs=Counter((a,b)for y in R.values()for a,b in zip(list(y),list(y)[1:]))
assert len(pairs)==20 and set(pairs.values())=={2}
print('arm ms ticks HWM_KiB')
for a in arms:
    y=[v[a]for v in R.values()]
    print(a,*(round(st.median(float(v[k])for v in y),3)for k in ['ms','ticks','hwm']))
for a,b in [('tour','open'),('eager','open'),('delay','open'),('broad','open'),('eager','tour'),('delay','tour'),('broad','tour'),('delay','eager'),('broad','eager'),('broad','delay')]:
    def ratios(k):return [float(v[a][k])/float(v[b][k])for v in R.values()]
    z=ratios('ms')
    print(a+'/'+b,'wall %.4f range %.4f..%.4f faster %d/10 ticks %.4f hwm %.4f'%(st.median(z),min(z),max(z),sum(x<1 for x in z),st.median(ratios('ticks')),st.median(ratios('hwm'))))
