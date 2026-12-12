"""Paid crossing, one process per arm. Never pin to CPUs outside our own quota."""
import csv,os,random,resource,statistics as st,subprocess,sys
from pathlib import Path
arms=['tour_sk','raw_sk','cursor_sk','ordinal_sk','chron_sk']
workers=(3,1,9)
if len(sys.argv)==2:
    groups={}
    for row in csv.DictReader(open(sys.argv[1])):
        if int(row['round'])>0:
            groups.setdefault(int(row['workers']),{}).setdefault(int(row['round']),{})[row['arm']]=row
    assert tuple(groups)==workers
    for n,g in groups.items():
        assert len(g)==10
        assert all(set(v)==set(arms) for v in g.values())
        for a in arms:
            assert sorted(int(v[a]['position']) for v in g.values())==[x//2 for x in range(10)]
        for col in ('ms','cpu'):
            print(n,col,', '.join(f'{a} {st.median(float(v[a][col]) for v in g.values()):.3f}' for a in arms))
            for ref in arms[:3]:
                for arm in arms[arms.index(ref)+1:]:
                    ratios=[float(v[arm][col])/float(v[ref][col]) for v in g.values()]
                    print(' ',arm,ref,'median %.4f range %.4f..%.4f below %d/%d'%(st.median(ratios),min(ratios),max(ratios),sum(x<1 for x in ratios),len(ratios)))
    sys.exit(0)
work,data=map(Path,sys.argv[1:3])
corpus=data/'wiki.bz2'
rng=random.Random(150931)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['arm','round','position','workers','ms','bytes','sum','cpu'])
os.sched_setaffinity(0,sorted(os.sched_getaffinity(0))[:4])
def cpu():
    r=resource.getrusage(resource.RUSAGE_CHILDREN)
    return (r.ru_utime+r.ru_stime)*1000
for n in workers:
    rng.shuffle(arms)
    ds=[(s,d) for s in (1,-1) for d in range(5)]
    rng.shuffle(ds)
    for j,(s,d) in enumerate([(1,0),*ds]):
        order=[arms[(s*a+d)%5] for a in (0,1,4,2,3)]
        for h,name in enumerate(order):
            t=cpu()
            proc=subprocess.run([work/name,corpus,str(n),'1'],check=True,capture_output=True,text=True)
            cost=cpu()-t
            assert not proc.stderr
            row=proc.stdout.strip().split(',')
            assert row[2:]==['838800784','594502867facfb94']
            out.writerow([name,j,h,*row,f'{cost:.3f}'])
            sys.stdout.flush()
