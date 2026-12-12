"""Mirror cross.py with independently fresh pooled workers and matched builds."""
import csv,os,random,resource,statistics as st,subprocess,sys
from pathlib import Path
if len(sys.argv)==2:
    groups={}
    for row in csv.DictReader(open(sys.argv[1])):
        if int(row['round'])>0:
            k=int(row['workers']),row['arm'].endswith('_sk')
            groups.setdefault(k,{}).setdefault(int(row['round']),{})[row['arm'].removesuffix('_sk')]=row
    for k,g in groups.items():
        assert len(g)==(16 if k[0]==3 else 8)
        for col in ('ms','cpu'):
            arms=list(next(iter(g.values())))
            for arm in sorted(arms):
                if arm=='open':continue
                ratios=[float(v[arm][col])/float(v['open'][col]) for v in g.values()]
                a,b=map(lambda key:st.median(float(v[key][col]) for v in g.values()),('open',arm))
                print(*k,arm,col,'%.2f %.2f paired %.4f range %.4f..%.4f below %d/%d'%(a,b,st.median(ratios),min(ratios),max(ratios),sum(x<1 for x in ratios),len(ratios)))
    sys.exit(0)
work,data=map(Path,sys.argv[1:3])
corpus=data/'wiki.bz2'
rng=random.Random(23198)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['arm','round','position','workers','ms','bytes','sum','cpu'])
os.sched_setaffinity(0,sorted(os.sched_getaffinity(0))[:4])
def cpu():
    r=resource.getrusage(resource.RUSAGE_CHILDREN)
    return (r.ru_utime+r.ru_stime)*1000
for workers,count in [(3,16),(1,8),(9,8)]:
    arms=['open','tour','open_sk','tour_sk']
    if len(sys.argv)>3: arms=sys.argv[3:]
    assert len(arms)==4
    for rep in range(count//4):
        rng.shuffle(arms)
        ds=[0,1,2,3]
        rng.shuffle(ds)
        if rep==0:ds.insert(0,4)
        for j,d in enumerate(ds):
            order=[arms[(a+d)%4] for a in [0,1,3,2]]
            for h,name in enumerate(order):
                t=cpu()
                proc=subprocess.run([work/name,corpus,str(workers),'1'],check=True,capture_output=True,text=True)
                cost=cpu()-t
                assert not proc.stderr
                row=proc.stdout.strip().split(',')
                assert row[2:]==['838800784','594502867facfb94']
                out.writerow([name,4*rep+j+(rep>0),h,*row,f'{cost:.3f}'])
                sys.stdout.flush()
