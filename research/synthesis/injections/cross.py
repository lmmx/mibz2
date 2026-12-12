"""Counterbalance four releases across the trial positions. No fit or outlier deletion."""
import csv, os, pathlib, random, resource, statistics, subprocess, sys
if len(sys.argv)==2:
    cells={}
    for row in csv.DictReader(open(sys.argv[1])):
        r=int(row['round'])
        if r>0: cells.setdefault(r,{})[row['arm']]=row
    assert len(cells)==16 and all(len(c)==4 for c in cells.values())
    for col in ['ms','cpu']:
        for a in ['open','seams','sequential','combined','interaction']:
            values=[]
            for c in cells.values():
                x={k:float(v[col]) for k,v in c.items()}
                if a=='interaction':
                    values.append((x['combined']*x['open'])/(x['seams']*x['sequential']))
                else: values.append(x[a]/x['open'])
            print(col,a,'median {:.4f} range {:.4f}..{:.4f} below {}'.format(statistics.median(values),min(values),max(values),sum(x<1 for x in values)))
    sys.exit(0)
work,diag,data=map(pathlib.Path,sys.argv[1:4])
corpus=data/'wiki.bz2'
arms=[work/'open',diag/'seams',work/'sequential',work/'combined']
rng=random.Random(2914)
out=csv.writer(sys.stdout,lineterminator='\n')
out.writerow(['arm','round','position','workers','ms','bytes','sum','cpu'])
os.sched_setaffinity(0,sorted(os.sched_getaffinity(0))[:4])
def cpu():
    r=resource.getrusage(resource.RUSAGE_CHILDREN)
    return (r.ru_utime+r.ru_stime)*1000
def trial(order,j):
    for h,path in enumerate(order):
        t=cpu()
        r=subprocess.run([path,corpus,'3','1'],check=True,capture_output=True,text=True)
        cost=cpu()-t
        assert not r.stderr
        row=r.stdout.strip().split(',')
        assert row[2:]==['838800784','594502867facfb94']
        out.writerow([path.name,j,h,*row,f'{cost:.3f}'])
        sys.stdout.flush()
trial(arms,0)
for rep in range(4):
    rng.shuffle(arms)
    ds=[0,1,2,3]
    rng.shuffle(ds)
    for j,d in enumerate(ds):
        trial([arms[(a+d)%4] for a in [0,1,3,2]],1+4*rep+j)
